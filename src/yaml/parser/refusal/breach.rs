//! Which limit of the read an error of the parser is about, with its value and
//! its wording: the one table to extend when the parser counts another limit.

use super::RefusalKind;
use crate::limit::Limit;
use crate::yaml::limits::Limits;
use serde_saphyr::budget::BudgetBreach;

/// A limit the parser stopped at.
pub(super) struct Breach {
    limit: Limit,
    /// The value of the limit in this read: the one the caller sets, not the
    /// parser's, which may be a little higher ([`Limits::parser_depth`]).
    most: usize,
    /// The reason in this crate's words; `None` where the parser's own serve.
    pub(super) words: Option<String>,
}

impl Breach {
    pub(super) fn kind(&self) -> RefusalKind {
        RefusalKind::OverLimit {
            limit: self.limit,
            most: self.most,
        }
    }

    /// Which of the `limits` it is set to the parser refused a document over;
    /// `None` for any other error.
    #[expect(
        clippy::disallowed_types,
        reason = "the door itself: the parser's error is read for the limit it names"
    )]
    pub(super) fn of(err: &serde_saphyr::Error, limits: &Limits) -> Option<Breach> {
        use serde_saphyr::Error as E;
        let (limit, most, words) = match err.original_error() {
            E::AliasReplayLimitExceeded { .. } => (Limit::AliasEvents, limits.alias_events(), None),
            E::AliasReplayStackDepthExceeded { .. } => (Limit::Depth, limits.depth(), None),
            E::Budget { breach, .. } => return Breach::of_budget(breach, limits),
            _ => return None,
        };
        Some(Breach { limit, most, words })
    }

    /// The budgets left out are the ones no document reaches: `parser.rs` sets
    /// them to no limit, or they count what this crate does not read (comments,
    /// merges, a second document).
    fn of_budget(breach: &BudgetBreach, limits: &Limits) -> Option<Breach> {
        let (limit, most, words) = match breach {
            BudgetBreach::Depth { .. } => (Limit::Depth, limits.depth(), None),
            BudgetBreach::Nodes { .. } => {
                let most = limits.nodes();
                let words = format!(
                    "the document holds more than {most} keys, values, lists and mappings in \
                     all, aliases expanded"
                );
                (Limit::Nodes, most, Some(words))
            }
            BudgetBreach::ScalarBytes { .. } => {
                let most = limits.text_bytes();
                let words = format!(
                    "the text of the document, aliases expanded, is over {most} bytes in all"
                );
                (Limit::TextBytes, most, Some(words))
            }
            BudgetBreach::RecordedAnchorBytes { .. } => {
                let most = limits.anchored_text_bytes();
                let words = format!(
                    "the text under the anchors (&name) of the document is over {most} bytes in all"
                );
                (Limit::AnchoredTextBytes, most, Some(words))
            }
            BudgetBreach::RecordedAnchorEvents { .. } => {
                let most = limits.anchored_values();
                let words = format!(
                    "the anchors (&name) of the document hold more than {most} values in all; \
                     anchor less content, or remove the anchors that no alias uses"
                );
                (Limit::AnchoredValues, most, Some(words))
            }
            _ => return None,
        };
        Some(Breach { limit, most, words })
    }
}
