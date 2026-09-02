use thiserror::Error;

#[derive(Error, Debug, Clone)]
pub enum GatewayError {
    #[error("Route not found: {0}")]
    RouteNotFound(String),

    #[error("Service not found: {0}")]
    ServiceNotFound(String),

    #[error("No healthy upstream targets available for service: {0}")]
    NoHealthyUpstreams(String),

    #[error("Upstream request failed: {0}")]
    UpstreamError(String),

    #[error("Upstream timeout: {0}")]
    UpstreamTimeout(String),

    #[error("Rate limit exceeded")]
    RateLimitExceeded,

    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    #[error("Forbidden: {0}")]
    Forbidden(String),

    #[error("Security policy violation: {0}")]
    SecurityViolation(String),

    #[error("Circuit breaker is OPEN for service: {0}")]
    CircuitBreakerOpen(String),

    #[error("Payload too large: max {0} bytes")]
    PayloadTooLarge(usize),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Internal gateway error: {0}")]
    Internal(String),

    #[error("SSRF Protection blocked destination: {0}")]
    SsrfBlocked(String),
}

pub type Result<T> = std::result::Result<T, GatewayError>;

impl GatewayError {
    pub fn status_code(&self) -> u16 {
        match self {
            GatewayError::RouteNotFound(_) => 404,
            GatewayError::ServiceNotFound(_) => 503,
            GatewayError::NoHealthyUpstreams(_) => 503,
            GatewayError::UpstreamTimeout(_) => 504,
            GatewayError::UpstreamError(_) => 502,
            GatewayError::RateLimitExceeded => 429,
            GatewayError::Unauthorized(_) => 401,
            GatewayError::Forbidden(_) => 403,
            GatewayError::SecurityViolation(_) => 403,
            GatewayError::CircuitBreakerOpen(_) => 503,
            GatewayError::PayloadTooLarge(_) => 413,
            GatewayError::InvalidConfig(_) => 500,
            GatewayError::Internal(_) => 500,
            GatewayError::SsrfBlocked(_) => 403,
        }
    }

    pub fn error_code(&self) -> &'static str {
        match self {
            GatewayError::RouteNotFound(_) => "ROUTE_NOT_FOUND",
            GatewayError::ServiceNotFound(_) => "SERVICE_NOT_FOUND",
            GatewayError::NoHealthyUpstreams(_) => "NO_HEALTHY_UPSTREAMS",
            GatewayError::UpstreamTimeout(_) => "GATEWAY_TIMEOUT",
            GatewayError::UpstreamError(_) => "BAD_GATEWAY",
            GatewayError::RateLimitExceeded => "RATE_LIMIT_EXCEEDED",
            GatewayError::Unauthorized(_) => "UNAUTHORIZED",
            GatewayError::Forbidden(_) => "FORBIDDEN",
            GatewayError::SecurityViolation(_) => "SECURITY_VIOLATION",
            GatewayError::CircuitBreakerOpen(_) => "CIRCUIT_BREAKER_OPEN",
            GatewayError::PayloadTooLarge(_) => "PAYLOAD_TOO_LARGE",
            GatewayError::InvalidConfig(_) => "INVALID_CONFIGURATION",
            GatewayError::Internal(_) => "INTERNAL_ERROR",
            GatewayError::SsrfBlocked(_) => "SSRF_BLOCKED",
        }
    }
}
