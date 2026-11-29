#![allow(dead_code)]

pub mod config;
pub mod queue;
pub mod sender;
pub mod service;
pub mod smtp;
pub mod templates;
pub mod worker;

pub use service::init_from_env;
