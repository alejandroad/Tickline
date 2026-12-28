//! What a chart promises, seen from outside.
//!
//! One crate with a module per behaviour, so the tests share helpers and link
//! once.

#![allow(clippy::pedantic)]

mod api;
mod axes;
mod calendar;
mod common;
mod data;
mod layout;
mod marks;
mod output;
mod parse;
mod properties;
mod series;
mod snapshot;
mod theme;
mod words;
