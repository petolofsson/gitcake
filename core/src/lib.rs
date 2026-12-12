#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

pub mod cake_file;
pub mod error;
pub mod git;
pub mod models;
pub mod repo;
mod storage;
pub mod task_file;
