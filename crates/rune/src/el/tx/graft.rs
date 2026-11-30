//! `Tx::a11y_graft` and kin: a handler's accessibility commands, carried out right after it
//! runs, beside the clipboard and window requests it asks of the same `Tx`.

use std::fmt;
use std::sync::Arc;

use accesskit::{ActionRequest, TreeId, TreeUpdate};

use crate::runtime::Runtime;
use crate::Tx;

/// One accessibility command a handler queued. The runtime applies them in the order they
/// were asked, so a graft can be registered and its first tree delivered in one handler.
#[derive(Clone)]
pub(crate) enum A11yCall {
    /// [`Tx::a11y_graft`]: the element's key and the host's tree.
    Graft(String, TreeId),
    /// [`Tx::a11y_ungraft`].
    Ungraft(TreeId),
    /// [`Tx::a11y_subtree`].
    Subtree(TreeUpdate),
    /// [`Tx::a11y_action_handler`]: the latest one asked wins.
    Action(Arc<dyn Fn(TreeId, ActionRequest) + Send + Sync>),
}

impl fmt::Debug for A11yCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            A11yCall::Graft(key, tree) => f.debug_tuple("Graft").field(key).field(tree).finish(),
            A11yCall::Ungraft(tree) => f.debug_tuple("Ungraft").field(tree).finish(),
            A11yCall::Subtree(update) => f.debug_tuple("Subtree").field(&update.tree_id).finish(),
            A11yCall::Action(_) => f.write_str("Action(..)"),
        }
    }
}

impl Tx {
    /// Graft a host's own AccessKit tree (an embedded page's, say) under the element keyed
    /// `parent`, as [`Runtime::a11y_graft`] does; the runtime carries it out right after this
    /// handler. A command queue reports no result, so a tree that cannot graft (the root tree,
    /// or one already grafted) is silently left out: ask [`Runtime::a11y_graft`] directly when
    /// the answer matters.
    ///
    /// The element is found by key when the tree next builds, so the graft may be asked for
    /// before the element exists.
    pub fn a11y_graft(&mut self, parent: &str, tree: TreeId) {
        self.a11y_calls.push(A11yCall::Graft(parent.to_owned(), tree));
    }

    /// Stop grafting `tree`, as [`Runtime::a11y_ungraft`] does.
    pub fn a11y_ungraft(&mut self, tree: TreeId) {
        self.a11y_calls.push(A11yCall::Ungraft(tree));
    }

    /// Hand one of a grafted tree's own updates to the adapter, as [`Runtime::a11y_subtree`]
    /// does. A handler may queue several; they go out in the order asked, after this tree's
    /// next update, once the graft node is in the adapter.
    pub fn a11y_subtree(&mut self, update: TreeUpdate) {
        self.a11y_calls.push(A11yCall::Subtree(update));
    }

    /// Where actions aimed at a grafted tree go, as [`Runtime::a11y_action_handler`] sets:
    /// [`Runtime`] runs none of them itself. The last handler asked for in a transaction wins,
    /// replacing any earlier one and staying until another replaces it.
    pub fn a11y_action_handler(&mut self, handler: Box<dyn Fn(TreeId, ActionRequest) + Send + Sync>) {
        self.a11y_calls.push(A11yCall::Action(Arc::from(handler)));
    }
}

impl<S: 'static> Runtime<S> {
    /// Carries out the accessibility commands a handler queued, in the order it asked.
    pub(crate) fn apply_a11y_calls(&mut self, tx: &mut Tx) {
        for call in std::mem::take(&mut tx.a11y_calls) {
            match call {
                A11yCall::Graft(parent, tree) => { self.a11y_graft(&parent, tree); }
                A11yCall::Ungraft(tree) => { self.a11y_ungraft(tree); }
                A11yCall::Subtree(update) => { self.a11y_subtree(update); }
                A11yCall::Action(handler) => { self.a11y.action = Some(handler); }
            }
        }
    }
}
