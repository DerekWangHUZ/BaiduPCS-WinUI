// 二维码登录功能实现

use crate::auth::constants::*;
use crate::auth::user_info::parse_user_info;
use crate::auth::{QRCode, QRCodeStatus, UserAuth};
use crate::common::ProxyConfig;
use anyhow::{anyhow, Context, Result};
use reqwest::Client;
use serde_json::Value;
use tracing::{debug, info, warn};

#[derive(Debug, Clone, PartialEq, Eq)]
enum QrPollSignal {
    Confirmed(String),
    Scanned,
    Waiting,
    Expired,
    Failed(String),
}

/// 二维码登录客户端
pub struct QRCodeAuth {
    client: Client,
    baiduid: std::sync::Arc<std::sync::Mutex<Option<String>>>, // 存储从 fetch_qrcode_sign 获取的 BAIDUID
}

impl QRCodeAuth {
    /// 创建新的二维码登录客户端
    pub fn new() -> Result<Self> {
        Self::new_with_proxy(None)
    }

    /// 创建新的二维码登录客户端（支持代理配置）
    pub fn new_with_proxy(proxy_config: Option<&ProxyConfig>) -> Result<Self> {
        let mut builder = Client::builder()
            .cookie_store(true)
            .user_agent(USER_AGENT)
            // 二维码生成/确认是交互式接口，必须快速失败，不能让 UI 无限等待。
            // 状态轮询是百度约 30 秒的长轮询，在 poll_status 中单独放宽超时。
            .connect_timeout(std::time::Duration::from_secs(5))
            .timeout(std::time::Duration::from_secs(10));

        if let Some(proxy) = proxy_config {
            builder = proxy.apply_to_builder(builder)?;
        }

        let client = builder.build().context("Failed to create HTTP client")?;

        Ok(Self {
            client,
            baiduid: std::sync::Arc::new(std::sync::Mutex::new(None)),
        })
    }

    /// 生成登录二维码
    ///
    /// 调用百度API获取二维码sign，并下载百度生成的二维码图片
    pub async fn generate_qrcode(&self) -> Result<QRCode> {
        info!("开始生成登录二维码");

        // 步骤1: 获取二维码sign
        let (sign, _api_url) = self.fetch_qrcode_sign().await?;

        // 步骤2: 构建百度二维码图片API的URL
        // 使用 lp=mobile 让二维码支持APP扫描
        let qrcode_image_url = format!(
            "{}?sign={}&lp=mobile&qrloginfrom=mobile&tpl={}",
            API_QRCODE_IMAGE, sign, APP_TEMPLATE
        );

        // 步骤3: 下载百度生成的二维码图片并转为base64
        // 百度返回的PNG图片中已经包含了正确的登录确认页面URL
        let image_base64 = self.download_qrcode_image(&qrcode_image_url).await?;

        info!("二维码下载成功");

        Ok(QRCode {
            sign,
            image_base64,
            qrcode_url: qrcode_image_url,
            created_at: chrono::Utc::now().timestamp(),
        })
    }

    /// 确认二维码登录，获取真正的BDUSS和用户信息
    ///
    /// 参数:
    /// - v_code: 轮询返回的 v 字段
    /// - _sign: 二维码的 sign（暂未使用，保留以备将来使用）
    ///
    /// 返回: UserAuth (包含完整的用户信息)
    async fn confirm_qrcode_login(&self, v_code: &str, _sign: &str) -> Result<UserAuth> {
        info!("调用二维码登录确认接口");

        // 构建确认登录接口URL
        let timestamp = chrono::Utc::now().timestamp_millis();
        let redirect_url = "https://pan.baidu.com/disk/main";

        let url = format!(
            "{}?v={}&bduss={}&u={}&tpl={}&qrcode=1&apiver={}&tt={}",
            API_QRCODE_LOGIN,
            timestamp,
            v_code,
            urlencoding::encode(redirect_url),
            APP_TEMPLATE,
            API_VERSION,
            timestamp
        );

        // 调用接口
        let resp = self
            .client
            .get(&url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .context("Failed to confirm qrcode login")?;

        // 提取 Set-Cookie 中的所有重要 Cookie
        let mut bduss = String::new();
        let mut stoken = String::new();
        let mut ptoken = String::new();
        let mut baiduid = String::new();
        let mut cookie_pairs = Vec::new(); // 存储 name=value 对

        // 辅助函数: 提取 Cookie 值
        let extract_cookie_value = |cookie_str: &str, name: &str| -> String {
            if let Some(start) = cookie_str.find(&format!("{}=", name)) {
                let value_part = &cookie_str[start + name.len() + 1..];
                if let Some(end) = value_part.find(';') {
                    value_part[..end].to_string()
                } else {
                    value_part.to_string()
                }
            } else {
                String::new()
            }
        };

        // 遍历所有的 Set-Cookie 响应头
        for cookie_header in resp.headers().get_all("set-cookie") {
            let cookie_str = cookie_header.to_str().unwrap_or("");

            // 提取 Cookie 的 name=value 部分 (第一个分号之前)
            if let Some(semicolon_pos) = cookie_str.find(';') {
                let name_value = &cookie_str[..semicolon_pos];
                if !name_value.is_empty() {
                    cookie_pairs.push(name_value.to_string());
                }
            } else {
                cookie_pairs.push(cookie_str.to_string());
            }

            // 提取 BDUSS
            if cookie_str.contains("BDUSS=") && bduss.is_empty() {
                bduss = extract_cookie_value(cookie_str, "BDUSS");
            }

            // 提取 STOKEN
            if cookie_str.contains("STOKEN=") && stoken.is_empty() {
                stoken = extract_cookie_value(cookie_str, "STOKEN");
            }

            // 提取 PTOKEN
            if cookie_str.contains("PTOKEN=") && ptoken.is_empty() {
                ptoken = extract_cookie_value(cookie_str, "PTOKEN");
            }

            // 提取 BAIDUID
            if cookie_str.contains("BAIDUID=") && baiduid.is_empty() {
                baiduid = extract_cookie_value(cookie_str, "BAIDUID");
            }
        }

        if bduss.is_empty() {
            return Err(anyhow::anyhow!("未能从响应中提取BDUSS"));
        }

        // 从 fetch_qrcode_sign 中提取的 BAIDUID
        if baiduid.is_empty() {
            if let Some(ref saved_baiduid) = *self.baiduid.lock().unwrap() {
                baiduid = saved_baiduid.clone();
            }
        }

        let mut user = self
            .get_user_info(&bduss)
            .await
            .context("二维码登录用户信息验证失败")?;

        user.stoken = (!stoken.is_empty()).then_some(stoken);
        user.ptoken = (!ptoken.is_empty()).then_some(ptoken);
        user.baiduid = (!baiduid.is_empty()).then_some(baiduid);
        user.passid = cookie_pairs
            .iter()
            .find_map(|cookie| cookie.strip_prefix("PASSID=").map(str::to_string));
        user.cookies = (!cookie_pairs.is_empty()).then(|| cookie_pairs.join("; "));

        info!("二维码登录成功");
        Ok(user)
    }

    /// 从百度API获取二维码sign和imgurl
    ///
    /// 返回: (sign, imgurl)
    async fn fetch_qrcode_sign(&self) -> Result<(String, String)> {
        let url = format!(
            "{}?lp={}&qrloginfrom={}&gid=xxx&callback=tangram_guid_xxx&apiver={}&tt=xxx&tpl={}&_=xxx",
            API_GET_QRCODE, QR_LOGIN_PLATFORM, QR_LOGIN_FROM, API_VERSION, APP_TEMPLATE
        );

        let resp = self
            .client
            .get(url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .context("Failed to fetch qrcode sign")?;

        for cookie_header in resp.headers().get_all("set-cookie") {
            if let Ok(cookie_str) = cookie_header.to_str() {
                // 提取 BAIDUID
                if cookie_str.contains("BAIDUID=") {
                    if let Some(start) = cookie_str.find("BAIDUID=") {
                        let value_part = &cookie_str[start + 8..]; // "BAIDUID=" 长度为 8
                        if let Some(end) = value_part.find(';') {
                            let baiduid_value = value_part[..end].to_string();
                            *self.baiduid.lock().unwrap() = Some(baiduid_value);
                        }
                    }
                }
            }
        }

        let text = resp.text().await?;

        // 响应格式: tangram_guid_xxx({...})
        // 提取JSON部分
        let json_start = text.find('(').context("Invalid response format")?;
        let json_end = text.rfind(')').context("Invalid response format")?;
        let json_str = &text[json_start + 1..json_end];

        let json: Value =
            serde_json::from_str(json_str).context("Failed to parse qrcode response")?;

        // 提取完整的imgurl
        let imgurl = json["imgurl"]
            .as_str()
            .context("Failed to extract imgurl from response")?
            .to_string();

        // 从imgurl中提取sign
        let sign = imgurl
            .split("sign=")
            .nth(1)
            .and_then(|s| s.split('&').next())
            .context("Failed to extract sign from imgurl")?
            .to_string();

        Ok((sign, imgurl))
    }

    /// 下载百度生成的二维码图片并转为Base64编码
    async fn download_qrcode_image(&self, url: &str) -> Result<String> {
        debug!("开始下载二维码图片");

        // 下载二维码图片
        let resp = self
            .client
            .get(url)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .context("Failed to download QR code image")?;

        // 获取图片数据
        let image_bytes = resp
            .bytes()
            .await
            .context("Failed to read QR code image bytes")?;

        // 转换为Base64
        let base64_image =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &image_bytes);

        debug!("二维码图片下载完成，大小: {} bytes", image_bytes.len());

        Ok(format!("data:image/png;base64,{}", base64_image))
    }

    /// 生成二维码图片Base64编码（备用方法，不再使用）
    #[allow(dead_code)]
    fn generate_qrcode_image(&self, url: &str) -> Result<String> {
        use image::Luma;
        use qrcode::QrCode;

        // 生成二维码
        let code = QrCode::new(url.as_bytes()).context("Failed to generate QR code")?;

        // 渲染为图片
        let image = code.render::<Luma<u8>>().min_dimensions(200, 200).build();

        // 转换为PNG并编码为Base64
        let mut png_data = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut png_data),
                image::ImageFormat::Png,
            )
            .context("Failed to encode QR code image")?;

        let base64_image =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &png_data);

        Ok(format!("data:image/png;base64,{}", base64_image))
    }

    fn parse_qr_poll_response(json: &Value) -> Result<QrPollSignal> {
        let channel_v = match json.get("channel_v") {
            Some(Value::String(raw)) => serde_json::from_str::<Value>(raw).ok(),
            Some(Value::Object(_)) => json.get("channel_v").cloned(),
            _ => None,
        };

        if let Some(channel_v) = channel_v.filter(Value::is_object) {
            if let Some(v_code) = channel_v
                .get("v")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                return Ok(QrPollSignal::Confirmed(v_code.to_string()));
            }

            let status = channel_v
                .get("status")
                .and_then(parse_i64)
                .ok_or_else(|| anyhow!("二维码状态响应缺少有效 status"))?;

            return Ok(match status {
                1 => QrPollSignal::Scanned,
                0 => QrPollSignal::Waiting,
                -1 | -2 => QrPollSignal::Expired,
                _ => QrPollSignal::Failed("二维码状态异常，请重新扫码".to_string()),
            });
        }

        Ok(match json.get("errno").and_then(parse_i64) {
            Some(1) => QrPollSignal::Waiting,
            Some(code) if code < 0 => QrPollSignal::Expired,
            _ => QrPollSignal::Failed("二维码状态响应无效，请重新扫码".to_string()),
        })
    }

    /// 轮询扫码状态
    ///
    /// 查询用户是否扫码及登录状态
    pub async fn poll_status(&self, sign: &str) -> Result<QRCodeStatus> {
        debug!("轮询二维码状态");

        let url = format!(
            "{}?channel_id={}&tpl={}&apiver={}&tt={}",
            API_QRCODE_POLL,
            sign,
            APP_TEMPLATE,
            API_VERSION,
            chrono::Utc::now().timestamp_millis()
        );

        let resp = self
            .client
            .get(&url)
            // 百度 /channel/unicast 是长轮询：无扫码事件时约 30 秒才返回。
            // 使用客户端默认的 10 秒会把正常的“等待扫码”误判为网络失败。
            .timeout(std::time::Duration::from_secs(40))
            .send()
            .await
            .context("Failed to poll qrcode status")?;

        let json: Value = resp
            .json()
            .await
            .context("Failed to parse status response")?;

        match Self::parse_qr_poll_response(&json)? {
            QrPollSignal::Confirmed(v_code) => {
                match self.confirm_qrcode_login(&v_code, sign).await {
                    Ok(user) => Ok(QRCodeStatus::Success {
                        token: user.bduss.clone(),
                        user,
                    }),
                    Err(e) => {
                        warn!("二维码登录确认失败: {}", e);
                        Ok(QRCodeStatus::Failed {
                            reason: "登录确认失败，请重新扫码".to_string(),
                        })
                    }
                }
            }
            QrPollSignal::Scanned => {
                info!("用户已扫码，等待确认");
                Ok(QRCodeStatus::Scanned)
            }
            QrPollSignal::Waiting => Ok(QRCodeStatus::Waiting),
            QrPollSignal::Expired => Ok(QRCodeStatus::Expired),
            QrPollSignal::Failed(reason) => Ok(QRCodeStatus::Failed { reason }),
        }
    }

    /// 验证BDUSS是否有效
    ///
    /// 通过调用网盘用户信息接口来验证BDUSS
    /// 如果返回成功，说明BDUSS有效
    /// 如果返回错误，说明BDUSS已失效
    pub async fn verify_bduss(&self, bduss: &str) -> Result<bool> {
        info!("验证BDUSS是否有效");

        // 尝试获取用户信息
        match self.get_user_info(bduss).await {
            Ok(_) => {
                info!("BDUSS有效");
                Ok(true)
            }
            Err(e) => {
                // 区分网络/代理错误与真正的 BDUSS 失效
                // 网络错误应传播为 Err，避免调用方误删 session
                if Self::is_network_error(&e) {
                    warn!("BDUSS验证遇到网络错误（可能是代理故障）: {}", e);
                    Err(e)
                } else {
                    warn!("BDUSS已失效: {}", e);
                    Ok(false)
                }
            }
        }
    }

    /// 判断 anyhow 错误链中是否包含网络/连接层错误
    fn is_network_error(err: &anyhow::Error) -> bool {
        for cause in err.chain() {
            if let Some(re) = cause.downcast_ref::<reqwest::Error>() {
                if re.is_connect() || re.is_timeout() || re.is_request() {
                    return true;
                }
            }
        }
        false
    }

    /// 通过百度网盘API获取用户信息
    ///
    /// 返回: UserAuth (包含完整的用户信息)
    async fn get_user_info(&self, bduss: &str) -> Result<UserAuth> {
        let url = format!(
            "{}?method=query&clienttype={}&app_id={}&web=1",
            API_USER_INFO, CLIENT_TYPE, BAIDU_APP_ID
        );

        let resp = self
            .client
            .get(&url)
            .header("Cookie", format!("{}={}", COOKIE_BDUSS, bduss))
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .context("Failed to fetch user info")?;

        let json: Value = resp.json().await.context("Failed to parse user info")?;

        parse_user_info(&json, bduss)
    }

    /// 获取用户UID
    pub async fn get_uid(&self, bduss: &str) -> Result<u64> {
        let user = self.get_user_info(bduss).await?;
        Ok(user.uid)
    }

    /// 获取用户名
    pub async fn get_username(&self, bduss: &str) -> Result<String> {
        let user = self.get_user_info(bduss).await?;
        Ok(user.username)
    }
}

fn parse_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_u64().and_then(|number| i64::try_from(number).ok()))
        .or_else(|| {
            value
                .as_str()
                .and_then(|text| text.trim().parse::<i64>().ok())
        })
}

impl Default for QRCodeAuth {
    fn default() -> Self {
        Self::new().expect("Failed to create QRCodeAuth")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_waiting_without_channel() {
        let signal = QRCodeAuth::parse_qr_poll_response(&json!({"errno": 1})).unwrap();

        assert_eq!(signal, QrPollSignal::Waiting);
    }

    #[test]
    fn parses_invalid_sign_as_expired() {
        let signal = QRCodeAuth::parse_qr_poll_response(&json!({"errno": -1})).unwrap();

        assert_eq!(signal, QrPollSignal::Expired);
    }

    #[test]
    fn parses_confirmed_v() {
        let payload = json!({
            "channel_v": json!({"status": 0, "v": "fake-v-code"}).to_string()
        });

        let signal = QRCodeAuth::parse_qr_poll_response(&payload).unwrap();

        assert_eq!(signal, QrPollSignal::Confirmed("fake-v-code".to_string()));
    }

    #[test]
    fn parses_scanned() {
        let payload = json!({
            "channel_v": json!({"status": 1}).to_string()
        });

        let signal = QRCodeAuth::parse_qr_poll_response(&payload).unwrap();

        assert_eq!(signal, QrPollSignal::Scanned);
    }

    #[test]
    fn malformed_missing_channel_is_not_waiting() {
        let signal = QRCodeAuth::parse_qr_poll_response(&json!({"unexpected": true})).unwrap();

        assert!(matches!(signal, QrPollSignal::Failed(_)));
    }

    #[test]
    fn malformed_channel_uses_timeout_errno() {
        let payload = json!({
            "errno": 1,
            "channel_v": "not-json"
        });

        let signal = QRCodeAuth::parse_qr_poll_response(&payload).unwrap();

        assert_eq!(signal, QrPollSignal::Waiting);
    }
}
