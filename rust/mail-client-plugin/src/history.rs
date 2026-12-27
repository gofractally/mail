//! Account-private history of letters fetched from Files. The source path
//! authenticates a sender only at fetch time. Anyone can seal a new box to
//! the published first-contact key, so a cached box plus an unprotected
//! sender field would not authenticate the author after replication.
//!
//! Bind the verified source and letter together under Mail's own Vault
//! extension. The public point for this operation always comes directly
//! from Vault, never from a row or a sender. A random 32-byte nonce and
//! the row key in each KEM context give each authenticated box its own
//! secret. No private key leaves Vault. No transaction is signed.

use crate::api::{self, CachedLetter, Letter, ReadState};
use crate::{letters, random};
use psibase_app_keys as keys;
use psibase_client_plugin::host::{self, AppKey, DecapItem, MAX_APP_ITEMS};
use psibase_client_plugin::{Batch, Error, Page, Result, Row, Table};
use psio::{PsszPack, PsszUnpack};
use std::collections::{BTreeMap, BTreeSet};

const LABEL: &str = "fetched";
const VERSION: &[u8] = b"mail.fetched/1";
const PAGE: u32 = 32;

/// The authenticated Files owner, digest of the original box and opened
/// letter. This entire record remains encrypted at rest.
#[derive(PsszPack, PsszUnpack)]
struct Fetched {
    owner: u64,
    source: [u8; 32],
    letter: Letter,
}

fn identity(owner: u64, user: u64, id: &[u8]) -> [u8; 32] {
    keys::sha256(&[&owner.to_le_bytes()[..], &user.to_le_bytes(), id].concat())
}

fn marker(user: u64, id: &[u8]) -> [u8; 32] {
    keys::sha256(&[&user.to_le_bytes()[..], id].concat())
}

fn account(user: &str) -> Result<u64> {
    letters::account(user)
        .map(|n| n.value)
        .ok_or_else(|| Error::new("not an account"))
}

fn context(row: &CachedLetter) -> Vec<u8> {
    [VERSION, &row.id, &row.nonce].concat()
}

async fn unlock(rows: &[CachedLetter]) -> Result<Vec<[u8; 32]>> {
    let mut out = Vec::with_capacity(rows.len());
    if rows.is_empty() {
        return Ok(out);
    }
    let point = host::app_pub(LABEL).await?;
    if point.len() != 33 {
        return Err(Error::new("invalid Vault point"));
    }
    for chunk in rows.chunks(MAX_APP_ITEMS) {
        let items = chunk
            .iter()
            .map(|row| DecapItem {
                eph: point.clone(),
                context: context(row),
            })
            .collect();
        let answers = host::app_decap(AppKey::plain(LABEL), point.clone(), items).await?;
        if answers.len() != chunk.len() {
            return Err(Error::new("missing Vault secret"));
        }
        for bytes in answers {
            out.push(
                bytes
                    .try_into()
                    .map_err(|_| Error::new("invalid Vault secret"))?,
            );
        }
    }
    Ok(out)
}

/// Generic tables are opaque to Supervisor. Reject malformed rows and key
/// substitution independently so a corrupt record cannot hide other mail.
async fn page<R: Row>(after: &mut String) -> Result<(Vec<R>, bool)> {
    let result = host::proxy()
        .table_range(R::NAME.to_string(), Page::after(PAGE, after.clone()))
        .await?;
    let more = result.page_info.has_next_page;
    if more && result.page_info.end_cursor <= *after {
        return Err(Error::new("Mail history cursor did not advance"));
    }
    *after = result.page_info.end_cursor;
    let rows = result
        .edges
        .into_iter()
        .filter_map(|edge| {
            let row = psio::from_pssz::<R>(&edge.node).ok()?;
            (letters::unhex(&edge.cursor)? == psio::to_key(&row.key())).then_some(row)
        })
        .collect();
    Ok((rows, more))
}

#[derive(Default)]
pub struct History {
    user: u64,
    letters: BTreeMap<[u8; 32], Letter>,
    sources: BTreeSet<(u64, [u8; 32])>,
    new: Vec<(CachedLetter, Fetched)>,
}

impl History {
    pub async fn load(user: &str) -> Result<Self> {
        let mut history = Self {
            user: account(user)?,
            ..Self::default()
        };
        let mut after = String::new();
        loop {
            let (mut rows, more) = page::<CachedLetter>(&mut after).await?;
            rows.retain(|r| r.sealed.len() <= api::MAX_BODY + 1024);
            let secrets = unlock(&rows).await?;
            for (row, secret) in rows.into_iter().zip(secrets) {
                let Ok(plain) = keys::box_open(&secret, &context(&row), &row.sealed) else {
                    continue;
                };
                let Ok(fetched) = psio::from_pssz::<Fetched>(&plain) else {
                    continue;
                };
                let Fetched {
                    owner,
                    source,
                    letter,
                } = fetched;
                let sender = psibase_client_plugin::names::AccountNumber::new(owner).text();
                if !valid(&letter, &sender, user)
                    || identity(owner, history.user, &letter.id) != row.id
                {
                    continue;
                }
                history.sources.insert((owner, source));
                history.letters.insert(row.id, letter);
            }
            if !more {
                break;
            }
        }
        Ok(history)
    }

    pub fn known(&self, from: &str, sealed: &[u8]) -> bool {
        account(from).is_ok_and(|owner| self.sources.contains(&(owner, keys::sha256(sealed))))
    }

    /// Only called after opening a box fetched from the named sender's path.
    pub fn received(
        &mut self,
        user: &str,
        from: &str,
        sealed: &[u8],
        letter: Letter,
    ) -> Result<bool> {
        if !valid(&letter, from, user) {
            return Ok(false);
        }
        let owner = account(from)?;
        let id = identity(owner, self.user, &letter.id);
        if !self.letters.contains_key(&id) {
            let row = CachedLetter {
                id,
                nonce: random()?,
                sealed: Vec::new(),
            };
            let fetched = Fetched {
                owner,
                source: keys::sha256(sealed),
                letter: letter.clone(),
            };
            self.new.push((row, fetched));
            self.letters.insert(id, letter);
        }
        Ok(true)
    }

    pub async fn messages(self) -> Result<Vec<api::Message>> {
        // Bounded writes. An unchanged fetch never republishes cache rows.
        let mut pending = self.new.into_iter();
        while pending.len() != 0 {
            let (mut rows, records): (Vec<_>, Vec<_>) =
                pending.by_ref().take(PAGE as usize).unzip();
            let secrets = unlock(&rows).await?;
            let mut batch = Batch::new();
            for ((row, fetched), secret) in rows.iter_mut().zip(records).zip(secrets) {
                row.sealed = keys::box_seal(&secret, &context(row), &psio::to_pssz(&fetched))
                    .map_err(|_| Error::new("cannot seal fetched mail"))?;
                batch = batch.put(row);
            }
            if !batch.commit().await? {
                return Err(Error::new("cannot store fetched mail"));
            }
        }
        let mut read = BTreeSet::new();
        let mut after = String::new();
        loop {
            let (rows, more) = page::<ReadState>(&mut after).await?;
            read.extend(rows.into_iter().map(|row| row.id));
            if !more {
                break;
            }
        }
        Ok(self
            .letters
            .into_values()
            .map(|letter| letters::message(&letter, !read.contains(&marker(self.user, &letter.id))))
            .collect())
    }
}

fn valid(letter: &Letter, from: &str, to: &str) -> bool {
    letters::is_for(letter, from, to)
        && letter.body.len() <= api::MAX_BODY
        && letter.subject.len() <= api::MAX_SUBJECT
        && !letter.subject.contains(['\n', '\r'])
}

pub async fn mark_read(user: &str, id: &[u8]) -> Result<()> {
    let row = ReadState {
        id: marker(account(user)?, id),
    };
    // A concurrent writer can only record the same fact.
    let _ = Table::<ReadState>::new().put_if(&row, None).await?;
    Ok(())
}
