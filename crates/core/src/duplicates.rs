use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DEFAULT_MAX_DUPLICATE_CANDIDATES: usize = 100_000;
pub const DEFAULT_MAX_DUPLICATE_VERIFICATIONS: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateCandidate {
    pub path: String,
    pub size: u64,
    pub sha256: [u8; 32],
}

impl DuplicateCandidate {
    pub fn new(path: impl Into<String>, size: u64, sha256: [u8; 32]) -> Self {
        Self {
            path: path.into(),
            size,
            sha256,
        }
    }

    pub fn sha256_hex(&self) -> String {
        encode_sha256(&self.sha256)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub size: u64,
    pub sha256: [u8; 32],
    pub members: Vec<String>,
    pub duplicate_logical_bytes: u64,
}

impl DuplicateGroup {
    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    pub fn sha256_hex(&self) -> String {
        encode_sha256(&self.sha256)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExactDuplicateAnalysis {
    pub groups: Vec<DuplicateGroup>,
    pub logical_duplicate_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateLimits {
    pub max_candidates: usize,
    pub max_verifications: usize,
}

impl Default for DuplicateLimits {
    fn default() -> Self {
        Self {
            max_candidates: DEFAULT_MAX_DUPLICATE_CANDIDATES,
            max_verifications: DEFAULT_MAX_DUPLICATE_VERIFICATIONS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DuplicateError<E> {
    CandidateLimitExceeded {
        limit: usize,
        observed: usize,
    },
    VerificationLimitExceeded {
        limit: usize,
        observed: usize,
    },
    EmptyPath,
    DuplicatePath {
        path: String,
    },
    BytesDiffer {
        representative: String,
        candidate: String,
    },
    Verification {
        representative: String,
        candidate: String,
        source: E,
    },
    LogicalBytesOverflow {
        size: u64,
        member_count: usize,
    },
}

impl<E: fmt::Display> fmt::Display for DuplicateError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CandidateLimitExceeded { limit, observed } => write!(
                formatter,
                "duplicate candidate limit exceeded: {observed} > {limit}"
            ),
            Self::VerificationLimitExceeded { limit, observed } => write!(
                formatter,
                "duplicate verification limit exceeded: {observed} > {limit}"
            ),
            Self::EmptyPath => formatter.write_str("duplicate candidate path is empty"),
            Self::DuplicatePath { path } => {
                write!(formatter, "duplicate candidate path repeated: {path}")
            }
            Self::BytesDiffer {
                representative,
                candidate,
            } => write!(
                formatter,
                "equal SHA-256 candidates differ byte-for-byte: {representative} and {candidate}"
            ),
            Self::Verification {
                representative,
                candidate,
                source,
            } => write!(
                formatter,
                "could not verify {representative} against {candidate}: {source}"
            ),
            Self::LogicalBytesOverflow { size, member_count } => write!(
                formatter,
                "logical duplicate byte count overflow: size={size}, members={member_count}"
            ),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for DuplicateError<E> {}

#[derive(Clone)]
pub struct Sha256Hasher {
    inner: Sha256,
}

impl Default for Sha256Hasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256Hasher {
    pub fn new() -> Self {
        Self {
            inner: Sha256::new(),
        }
    }

    pub fn update(&mut self, chunk: &[u8]) {
        self.inner.update(chunk);
    }

    pub fn finalize(self) -> [u8; 32] {
        self.inner.finalize().into()
    }
}

pub fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn sha256_chunks<I, B>(chunks: I) -> [u8; 32]
where
    I: IntoIterator<Item = B>,
    B: AsRef<[u8]>,
{
    let mut hasher = Sha256Hasher::new();
    for chunk in chunks {
        hasher.update(chunk.as_ref());
    }
    hasher.finalize()
}

pub fn encode_sha256(digest: &[u8; 32]) -> String {
    use std::fmt::Write as _;

    let mut output = String::with_capacity(64);
    for byte in digest {
        write!(&mut output, "{byte:02x}").expect("write to String");
    }
    output
}

/// Groups candidates by size and raw SHA-256, then verifies every duplicate
/// candidate once against a fixed representative through the caller's bounded
/// byte comparison callback.
pub fn group_verified_exact<E>(
    candidates: impl IntoIterator<Item = DuplicateCandidate>,
    limits: DuplicateLimits,
    mut verify_equal: impl FnMut(&DuplicateCandidate, &DuplicateCandidate) -> Result<bool, E>,
) -> Result<ExactDuplicateAnalysis, DuplicateError<E>> {
    let mut retained = Vec::with_capacity(limits.max_candidates.min(1024));
    for candidate in candidates {
        if retained.len() == limits.max_candidates {
            return Err(DuplicateError::CandidateLimitExceeded {
                limit: limits.max_candidates,
                observed: limits.max_candidates.saturating_add(1),
            });
        }
        retained.push(candidate);
    }
    let mut candidates = retained;
    if candidates.iter().any(|candidate| candidate.path.is_empty()) {
        return Err(DuplicateError::EmptyPath);
    }

    candidates.sort_unstable_by(|left, right| left.path.cmp(&right.path));
    for pair in candidates.windows(2) {
        if pair[0].path == pair[1].path {
            return Err(DuplicateError::DuplicatePath {
                path: pair[0].path.clone(),
            });
        }
    }

    let mut buckets: BTreeMap<(u64, [u8; 32]), Vec<DuplicateCandidate>> = BTreeMap::new();
    for candidate in candidates {
        buckets
            .entry((candidate.size, candidate.sha256))
            .or_default()
            .push(candidate);
    }

    let mut analysis = ExactDuplicateAnalysis::default();
    let mut verifications = 0usize;
    for ((size, sha256), bucket) in buckets {
        if bucket.len() < 2 {
            continue;
        }
        let representative = &bucket[0];
        let mut members = vec![representative.path.clone()];
        for candidate in &bucket[1..] {
            verifications = verifications.saturating_add(1);
            if verifications > limits.max_verifications {
                return Err(DuplicateError::VerificationLimitExceeded {
                    limit: limits.max_verifications,
                    observed: verifications,
                });
            }
            match verify_equal(representative, candidate) {
                Ok(true) => members.push(candidate.path.clone()),
                Ok(false) => {
                    return Err(DuplicateError::BytesDiffer {
                        representative: representative.path.clone(),
                        candidate: candidate.path.clone(),
                    });
                }
                Err(source) => {
                    return Err(DuplicateError::Verification {
                        representative: representative.path.clone(),
                        candidate: candidate.path.clone(),
                        source,
                    });
                }
            }
        }

        let duplicate_count = members.len() - 1;
        let duplicate_count =
            u64::try_from(duplicate_count).map_err(|_| DuplicateError::LogicalBytesOverflow {
                size,
                member_count: members.len(),
            })?;
        let duplicate_logical_bytes =
            size.checked_mul(duplicate_count)
                .ok_or(DuplicateError::LogicalBytesOverflow {
                    size,
                    member_count: members.len(),
                })?;
        analysis.logical_duplicate_bytes = analysis
            .logical_duplicate_bytes
            .checked_add(duplicate_logical_bytes)
            .ok_or(DuplicateError::LogicalBytesOverflow {
                size,
                member_count: members.len(),
            })?;
        analysis.groups.push(DuplicateGroup {
            size,
            sha256,
            members,
            duplicate_logical_bytes,
        });
    }
    Ok(analysis)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(path: &str, size: u64, sha256: [u8; 32]) -> DuplicateCandidate {
        DuplicateCandidate::new(path, size, sha256)
    }

    #[test]
    fn streaming_sha256_matches_known_vector_and_chunk_boundaries() {
        let expected: [u8; 32] =
            hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_bytes(b"abc"), expected);
        assert_eq!(sha256_chunks([b"a".as_slice(), b"bc".as_slice()]), expected);

        let mut hasher = Sha256Hasher::new();
        hasher.update(b"ab");
        hasher.update(b"c");
        assert_eq!(hasher.finalize(), expected);
        assert_eq!(
            encode_sha256(&expected),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn groups_verified_duplicates_in_stable_order() {
        let digest = sha256_bytes(b"same");
        let empty = sha256_bytes(b"");
        let other = sha256_bytes(b"other");
        let candidates = vec![
            candidate("z.txt", 4, digest),
            candidate("empty-b", 0, empty),
            candidate("other.txt", 5, other),
            candidate("a.txt", 4, digest),
            candidate("empty-a", 0, empty),
        ];
        let mut comparisons = Vec::new();
        let analysis = group_verified_exact(candidates, DuplicateLimits::default(), |rep, item| {
            comparisons.push((rep.path.clone(), item.path.clone()));
            Ok::<_, &'static str>(true)
        })
        .unwrap();

        assert_eq!(comparisons.len(), 2);
        assert!(comparisons.contains(&("a.txt".to_owned(), "z.txt".to_owned())));
        assert!(comparisons.contains(&("empty-a".to_owned(), "empty-b".to_owned())));
        assert_eq!(analysis.groups.len(), 2);
        assert_eq!(analysis.groups[0].members, ["empty-a", "empty-b"]);
        assert_eq!(analysis.groups[0].duplicate_logical_bytes, 0);
        assert_eq!(analysis.groups[1].members, ["a.txt", "z.txt"]);
        assert_eq!(analysis.groups[1].duplicate_logical_bytes, 4);
        assert_eq!(analysis.logical_duplicate_bytes, 4);
        assert_eq!(analysis.groups[1].member_count(), 2);
        assert_eq!(analysis.groups[1].sha256_hex(), encode_sha256(&digest));
    }

    #[test]
    fn equal_digest_but_unequal_bytes_fails_closed() {
        let digest = sha256_bytes(b"fixture");
        let error = group_verified_exact(
            [candidate("b.txt", 7, digest), candidate("a.txt", 7, digest)],
            DuplicateLimits::default(),
            |_, _| Ok::<_, ()>(false),
        )
        .unwrap_err();
        assert_eq!(
            error,
            DuplicateError::BytesDiffer {
                representative: "a.txt".to_owned(),
                candidate: "b.txt".to_owned(),
            }
        );
    }

    #[test]
    fn verification_failure_is_propagated_without_partial_groups() {
        let digest = sha256_bytes(b"fixture");
        let error = group_verified_exact(
            [candidate("a.txt", 7, digest), candidate("b.txt", 7, digest)],
            DuplicateLimits::default(),
            |_, _| Err("read interrupted"),
        )
        .unwrap_err();
        assert_eq!(
            error,
            DuplicateError::Verification {
                representative: "a.txt".to_owned(),
                candidate: "b.txt".to_owned(),
                source: "read interrupted",
            }
        );
    }

    #[test]
    fn different_sizes_or_digests_do_not_call_verifier() {
        let first = sha256_bytes(b"first");
        let second = sha256_bytes(b"second");
        let result = group_verified_exact(
            [
                candidate("same-size-a", 4, first),
                candidate("same-size-b", 4, second),
                candidate("other-size", 5, first),
            ],
            DuplicateLimits::default(),
            |_, _| -> Result<bool, ()> { panic!("non-duplicate bucket was verified") },
        )
        .unwrap();
        assert!(result.groups.is_empty());
        assert_eq!(result.logical_duplicate_bytes, 0);
    }

    #[test]
    fn limits_and_invalid_paths_are_rejected_before_work() {
        let digest = sha256_bytes(b"x");
        let candidates = vec![candidate("a", 1, digest), candidate("b", 1, digest)];
        let error = group_verified_exact(
            candidates.clone(),
            DuplicateLimits {
                max_candidates: 1,
                max_verifications: 10,
            },
            |_, _| Ok::<_, ()>(true),
        )
        .unwrap_err();
        assert_eq!(
            error,
            DuplicateError::CandidateLimitExceeded {
                limit: 1,
                observed: 2,
            }
        );

        let error = group_verified_exact(
            candidates,
            DuplicateLimits {
                max_candidates: 2,
                max_verifications: 0,
            },
            |_, _| -> Result<bool, ()> { panic!("verification limit was not checked") },
        )
        .unwrap_err();
        assert_eq!(
            error,
            DuplicateError::VerificationLimitExceeded {
                limit: 0,
                observed: 1,
            }
        );

        let error = group_verified_exact(
            [candidate("", 0, digest), candidate("a", 0, digest)],
            DuplicateLimits::default(),
            |_, _| Ok::<_, ()>(true),
        )
        .unwrap_err();
        assert_eq!(error, DuplicateError::EmptyPath);

        let error = group_verified_exact(
            [candidate("a", 1, digest), candidate("a", 1, digest)],
            DuplicateLimits::default(),
            |_, _| Ok::<_, ()>(true),
        )
        .unwrap_err();
        assert_eq!(
            error,
            DuplicateError::DuplicatePath {
                path: "a".to_owned(),
            }
        );
    }

    #[test]
    fn logical_byte_overflow_is_reported() {
        let digest = sha256_bytes(b"overflow");
        let error = group_verified_exact(
            [
                candidate("a", u64::MAX, digest),
                candidate("b", u64::MAX, digest),
                candidate("c", u64::MAX, digest),
            ],
            DuplicateLimits::default(),
            |_, _| Ok::<_, ()>(true),
        )
        .unwrap_err();
        assert!(matches!(error, DuplicateError::LogicalBytesOverflow { .. }));
    }

    fn hex(value: &str) -> [u8; 32] {
        let mut result = [0u8; 32];
        for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
            let text = std::str::from_utf8(pair).unwrap();
            result[index] = u8::from_str_radix(text, 16).unwrap();
        }
        result
    }
}
