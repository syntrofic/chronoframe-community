use anyhow::{Context, Result, ensure};
use futures_util::{StreamExt, stream::FuturesUnordered};
use std::{fmt::Debug, future::Future, time::Duration};
use tokio::sync::Notify;

pub fn capacity(name: &str, default: usize) -> Result<usize> {
    let value = match std::env::var(name) {
        Ok(value) => value.parse().with_context(|| format!("Invalid {name}"))?,
        Err(std::env::VarError::NotPresent) => default,
        Err(error) => return Err(error.into()),
    };
    ensure!(
        (1..=128).contains(&value),
        "{name} must be between 1 and 128"
    );
    Ok(value)
}

// One dispatcher per durable queue. Active requests make progress while SQLite claims
// the next job, and an empty queue costs one fallback poll regardless of concurrency.
pub async fn dispatch<T, E, C, F>(
    name: &'static str,
    limit: usize,
    wake: &Notify,
    claim: impl Fn() -> C,
    process: impl Fn(T) -> F,
) where
    C: Future<Output = Result<Option<T>, E>>,
    F: Future<Output = ()>,
    E: Debug,
{
    let mut active = FuturesUnordered::new();
    loop {
        while active.len() < limit {
            let next = claim();
            tokio::pin!(next);
            let result = loop {
                tokio::select! {
                    value = &mut next => break value,
                    Some(()) = active.next(), if !active.is_empty() => {}
                }
            };
            match result {
                Ok(Some(job)) => active.push(process(job)),
                Ok(None) => break,
                Err(error) => {
                    tracing::error!(queue = name, ?error, "Queue claim failed");
                    break;
                }
            }
        }
        tokio::select! {
            Some(())=active.next(), if !active.is_empty() => {}
            _=wake.notified() => {}
            _=tokio::time::sleep(Duration::from_millis(350)) => {}
        }
    }
}
