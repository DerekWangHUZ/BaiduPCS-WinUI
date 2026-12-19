use crate::auth::UserAuth;
use anyhow::{anyhow, Result};
use serde_json::Value;

const USERNAME_FIELDS: [&str; 3] = ["username", "baidu_name", "netdisk_name"];

pub fn parse_user_info(json: &Value, bduss: &str) -> Result<UserAuth> {
    let errno = parse_error_code(json, "errno")?;
    if errno.is_some_and(|code| code != 0) {
        return Err(anyhow!("BDUSS 无效（API errno 非零）"));
    }

    let error_code = parse_error_code(json, "error_code")?;
    if error_code.is_some_and(|code| code != 0) {
        return Err(anyhow!("BDUSS 无效（API error_code 非零）"));
    }

    if let Some(error_msg) = json.get("error_msg") {
        match error_msg {
            Value::Null => {}
            Value::String(msg) if msg.trim().is_empty() => {}
            Value::String(msg) if msg.trim().eq_ignore_ascii_case("success") => {}
            Value::String(msg) => {
                return Err(anyhow!("BDUSS 验证失败：{}", msg.trim()));
            }
            _ => return Err(anyhow!("BDUSS 验证失败：error_msg 格式无效")),
        }
    }

    let user_info = json
        .get("user_info")
        .and_then(Value::as_object)
        .ok_or_else(|| anyhow!("BDUSS 验证失败：响应中缺少用户信息"))?;

    if let Some(loginstate) = user_info.get("loginstate") {
        if !loginstate.is_null() {
            let state = parse_i64(loginstate)
                .ok_or_else(|| anyhow!("BDUSS 验证失败：loginstate 格式无效"))?;
            if state != 1 {
                return Err(anyhow!("BDUSS 无效或已过期，请重新从浏览器获取最新 Cookie"));
            }
        }
    }

    let uid = user_info
        .get("uk")
        .and_then(parse_uid)
        .or_else(|| user_info.get("user_id").and_then(parse_uid))
        .ok_or_else(|| anyhow!("BDUSS 无效或已过期，请重新从浏览器获取最新 Cookie"))?;

    let username = USERNAME_FIELDS
        .iter()
        .filter_map(|field| user_info.get(*field).and_then(Value::as_str))
        .map(str::trim)
        .find(|name| !name.is_empty())
        .ok_or_else(|| anyhow!("BDUSS 验证失败：响应中缺少用户名"))?
        .to_string();

    let nickname = user_info
        .get("username")
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .map(str::to_string);

    let avatar_url = user_info
        .get("photo")
        .and_then(Value::as_str)
        .or_else(|| user_info.get("avatar_url").and_then(Value::as_str))
        .filter(|url| !url.trim().is_empty())
        .map(str::to_string);

    let vip_type = if user_info.get("is_svip").and_then(parse_i64) == Some(1) {
        Some(2)
    } else if user_info.get("is_vip").and_then(parse_i64) == Some(1) {
        Some(1)
    } else {
        Some(0)
    };

    let total_space = json
        .get("total")
        .and_then(parse_u64)
        .or_else(|| user_info.get("total").and_then(parse_u64));
    let used_space = json
        .get("used")
        .and_then(parse_u64)
        .or_else(|| user_info.get("used").and_then(parse_u64));

    Ok(UserAuth::new_with_details(
        uid,
        username,
        bduss.to_string(),
        nickname,
        avatar_url,
        vip_type,
        total_space,
        used_space,
    ))
}

fn parse_error_code(json: &Value, field: &str) -> Result<Option<i64>> {
    match json.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => parse_i64(value)
            .map(Some)
            .ok_or_else(|| anyhow!("BDUSS 验证失败：{field} 格式无效")),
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

fn parse_uid(value: &Value) -> Option<u64> {
    parse_u64(value).filter(|uid| *uid != 0)
}

fn parse_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_i64().and_then(|number| u64::try_from(number).ok()))
        .or_else(|| {
            value
                .as_str()
                .and_then(|text| text.trim().parse::<u64>().ok())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_payload() -> Value {
        json!({
            "errno": 0,
            "error_code": 0,
            "error_msg": "success",
            "user_info": {
                "loginstate": 1,
                "uk": 123456789,
                "username": "tester",
                "photo": "https://example.test/avatar.png",
                "is_svip": 1
            },
            "total": 1024,
            "used": 256
        })
    }

    #[test]
    fn rejects_errno_only_failure() {
        let mut payload = valid_payload();
        payload.as_object_mut().unwrap().remove("error_code");
        payload["errno"] = json!(1);

        assert!(parse_user_info(&payload, "fake-bduss").is_err());
    }

    #[test]
    fn rejects_error_code_only_failure() {
        let mut payload = valid_payload();
        payload.as_object_mut().unwrap().remove("errno");
        payload["error_code"] = json!(1);

        assert!(parse_user_info(&payload, "fake-bduss").is_err());
    }

    #[test]
    fn rejects_error_code_when_errno_is_zero() {
        let mut payload = valid_payload();
        payload["errno"] = json!(0);
        payload["error_code"] = json!(-1);

        assert!(parse_user_info(&payload, "fake-bduss").is_err());
    }

    #[test]
    fn rejects_loginstate_zero() {
        let mut payload = valid_payload();
        payload["user_info"]["loginstate"] = json!(0);

        assert!(parse_user_info(&payload, "fake-bduss").is_err());
    }

    #[test]
    fn rejects_uid_zero() {
        let mut payload = valid_payload();
        payload["user_info"]["uk"] = json!(0);
        payload["user_info"]
            .as_object_mut()
            .unwrap()
            .remove("user_id");

        assert!(parse_user_info(&payload, "fake-bduss").is_err());
    }

    #[test]
    fn rejects_blank_username() {
        let mut payload = valid_payload();
        payload["user_info"]["username"] = json!("   ");
        payload["user_info"]
            .as_object_mut()
            .unwrap()
            .remove("baidu_name");
        payload["user_info"]
            .as_object_mut()
            .unwrap()
            .remove("netdisk_name");

        assert!(parse_user_info(&payload, "fake-bduss").is_err());
    }

    #[test]
    fn accepts_valid_payload() {
        let user = parse_user_info(&valid_payload(), "fake-bduss").unwrap();

        assert_eq!(user.uid, 123456789);
        assert_eq!(user.username, "tester");
        assert_eq!(user.vip_type, Some(2));
        assert_eq!(
            user.avatar_url.as_deref(),
            Some("https://example.test/avatar.png")
        );
        assert_eq!(user.total_space, Some(1024));
        assert_eq!(user.used_space, Some(256));
        assert_eq!(user.bduss, "fake-bduss");
    }

    #[test]
    fn accepts_numeric_strings_and_absent_loginstate() {
        let payload = json!({
            "user_info": {
                "user_id": "987654321",
                "baidu_name": "tester"
            },
            "total": "4096",
            "used": "512"
        });

        let user = parse_user_info(&payload, "fake-bduss").unwrap();

        assert_eq!(user.uid, 987654321);
        assert_eq!(user.total_space, Some(4096));
        assert_eq!(user.used_space, Some(512));
    }
}
