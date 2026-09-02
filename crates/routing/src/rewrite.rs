use hundaf_common::PathRewriteConfig;
use regex::Regex;

pub fn rewrite_path(path: &str, rewrite_config: &Option<PathRewriteConfig>) -> String {
    let rewrite = match rewrite_config {
        Some(r) => r,
        None => return path.to_string(),
    };

    if let Ok(re) = Regex::new(&rewrite.pattern) {
        re.replace(path, &rewrite.replacement).to_string()
    } else {
        path.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_rewrite() {
        let config = Some(PathRewriteConfig {
            pattern: r"^/api/v1/(.*)$".to_string(),
            replacement: "/internal/$1".to_string(),
        });
        let result = rewrite_path("/api/v1/students", &config);
        assert_eq!(result, "/internal/students");
    }
}
