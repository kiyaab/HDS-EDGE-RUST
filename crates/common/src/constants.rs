pub const HEADER_REQUEST_ID: &str = "x-request-id";
pub const HEADER_HUNDAF_EDGE: &str = "x-hundaf-edge";
pub const HEADER_HUNDAF_VERSION: &str = "x-hundaf-version";
pub const HEADER_HUNDAF_UPSTREAM: &str = "x-hundaf-upstream";
pub const HEADER_HUNDAF_LATENCY: &str = "x-hundaf-latency-ms";
pub const HEADER_HUNDAF_CACHE: &str = "x-hundaf-cache";

pub const GATEWAY_NAME: &str = "HUNDAF EDGE";
pub const GATEWAY_VERSION: &str = "0.1.0";
pub const BRAND_PRIMARY: &str = "#151A6B";
pub const BRAND_ACCENT: &str = "#FB780F";

pub const DEFAULT_MAX_BODY_SIZE: usize = 10 * 1024 * 1024; // 10MB
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;
pub const DEFAULT_CONNECT_TIMEOUT_SECS: u64 = 5;
