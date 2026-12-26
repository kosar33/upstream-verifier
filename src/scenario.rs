// =====================================================================================================================
// Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
// SPDX-License-Identifier: AGPL-3.0-only
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published by
// the Free Software Foundation, version 3.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
// =====================================================================================================================

//! Failure classification and the scenario map.
//!
//! The verifier must not turn a broken upstream or a rate limit into a
//! judgement about a model. These types keep that distinction explicit.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Auth,
    Forbidden,
    NotFound,
    Unsupported,
    RateLimited,
    GlobalRateLimited,
    Maintenance,
    NoChannel,
    ServerError,
    BadResponse,
    Timeout,
    Network,
    InvalidRequest,
    Unknown,
}

impl ErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auth => "auth",
            Self::Forbidden => "forbidden",
            Self::NotFound => "not_found",
            Self::Unsupported => "unsupported",
            Self::RateLimited => "rate_limited",
            Self::GlobalRateLimited => "global_rate_limited",
            Self::Maintenance => "maintenance",
            Self::NoChannel => "no_channel",
            Self::ServerError => "server_error",
            Self::BadResponse => "bad_response",
            Self::Timeout => "timeout",
            Self::Network => "network",
            Self::InvalidRequest => "invalid_request",
            Self::Unknown => "unknown",
        }
    }

    /// Failures that should stop the whole verification run, not blame one
    /// model. A model timeout or 5xx is handled by the per-model failure
    /// threshold instead.
    pub fn is_global(self) -> bool {
        matches!(
            self,
            Self::Auth | Self::Forbidden | Self::GlobalRateLimited | Self::Maintenance
        )
    }

    /// Failures that normally belong to one model-call result.
    pub fn is_model_specific(self) -> bool {
        matches!(
            self,
            Self::NotFound | Self::Unsupported | Self::NoChannel | Self::InvalidRequest
        )
    }

    /// A 5xx can be model-specific but becomes a run-wide stop after a
    /// threshold. This predicate is used by the caller for that threshold.
    pub fn is_server_error(self) -> bool {
        matches!(self, Self::ServerError)
    }

    /// Failures that are retried slowly and become an unavailability signal
    /// for this model after the threshold.
    pub fn is_transient(self) -> bool {
        matches!(
            self,
            Self::RateLimited
                | Self::ServerError
                | Self::BadResponse
                | Self::Timeout
                | Self::Network
                | Self::Unknown
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Responses,
    ChatCompletions,
}

impl Transport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Responses => "responses",
            Self::ChatCompletions => "chat_completions",
        }
    }
}

/// Classify an upstream HTTP response. The message is inspected only for a
/// few well-known markers; it is never published.
pub fn classify_http(status: u16, code: Option<&str>, message: Option<&str>) -> ErrorKind {
    let code_l = code.unwrap_or_default().to_lowercase();
    let msg_l = message.unwrap_or_default().to_lowercase();
    let maintenance_marker = msg_l.contains("technical")
        || msg_l.contains("maintenance")
        || msg_l.contains("техническ")
        || msg_l.contains("обслужив");
    let global_limit_marker = msg_l.contains("all channels")
        || msg_l.contains("все каналы")
        || msg_l.contains("all channel");
    let no_channel_marker = code_l.contains("no_channel")
        || msg_l.contains("no channel")
        || msg_l.contains("нет рабочих каналов");

    match status {
        401 => ErrorKind::Auth,
        403 => ErrorKind::Forbidden,
        404 => {
            if code_l.contains("model") || msg_l.contains("model") {
                ErrorKind::NotFound
            } else {
                ErrorKind::Unsupported
            }
        }
        429 => {
            if global_limit_marker {
                ErrorKind::GlobalRateLimited
            } else {
                ErrorKind::RateLimited
            }
        }
        503 => {
            if no_channel_marker {
                ErrorKind::NoChannel
            } else if maintenance_marker {
                ErrorKind::Maintenance
            } else {
                ErrorKind::ServerError
            }
        }
        500 | 502 | 504 => ErrorKind::ServerError,
        400 | 405 | 422 => {
            if msg_l.contains("image")
                || code_l.contains("unsupported")
                || msg_l.contains("unsupported")
            {
                ErrorKind::Unsupported
            } else {
                ErrorKind::InvalidRequest
            }
        }
        _ if status >= 500 => ErrorKind::ServerError,
        _ => ErrorKind::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_global_maintenance_separately_from_model_channel() {
        assert_eq!(
            classify_http(503, Some("maintenance"), Some("Идут технические работы")),
            ErrorKind::Maintenance
        );
        assert_eq!(
            classify_http(
                503,
                Some("no_channel_for_model"),
                Some("Для этой модели сейчас нет рабочих каналов")
            ),
            ErrorKind::NoChannel
        );
    }

    #[test]
    fn classifies_rate_limits() {
        assert_eq!(
            classify_http(429, None, Some("Все каналы под лимитом")),
            ErrorKind::GlobalRateLimited
        );
        assert_eq!(
            classify_http(429, None, Some("Лимит запросов")),
            ErrorKind::RateLimited
        );
    }

    #[test]
    fn auth_is_global() {
        assert!(ErrorKind::Auth.is_global());
        assert!(ErrorKind::Forbidden.is_global());
        assert!(ErrorKind::Maintenance.is_global());
        assert!(!ErrorKind::NoChannel.is_global());
        assert!(!ErrorKind::Forbidden.is_model_specific());
    }
}
