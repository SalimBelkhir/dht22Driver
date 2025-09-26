#![cfg_attr(not(test), no_std)]

pub mod error; 
pub use error::DhtError ;
pub mod dht22;
pub use dht22::{Dht22, Reading};
