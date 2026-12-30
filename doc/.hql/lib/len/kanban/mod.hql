/// The Kanban board's type: what makes a card of the vault an issue on the
/// board, read from its frontmatter.
module len.kanban

import core
import doc

/// The board's columns, in flow order. This is the one place they are listed
/// for HQL; `doc/issues/kanban.yaml` holds the order of the issues in each.
fn columns() : List<String> = ["backlog", "todo", "doing", "done"]

/// The name of a column of the board.
trait Column : Validator { }

impl Column for String {
    fn validate(self) : Bool = columns().contains(self)
}

/// The frontmatter of an issue.
///
/// The type is open: a card may carry other fields. `type: LenKanbanCard`
/// names the type, and the rules are what a card that names it has to meet.
///
/// `proposals` holds the identifiers of the proposals the issue carries, such
/// as `LEN-0021`. `related` names the sources and cards the work touches, and
/// `target` the release the issue is scheduled for.
type LenKanbanCard : DataContract = {
    type       : String
    column     : Column
    proposals? : List<String>
    related?   : String
    target?    : String

    require type == "LenKanbanCard" as names_the_type
}

/// Whether a card says it is an issue on the board, true or not.
fn names(card: Card) : Bool = card.header.type == "LenKanbanCard"

/// Everything that keeps a card from being a `LenKanbanCard`, in words.
/// Empty for a card that is one.
fn problems(card: Card) : List<String> =
    match card.header | validate(LenKanbanCard) {
        ok(_) => [],
        err(e) => e.violations | map(v => v.message) | List,
    }

/// Whether a card is a `LenKanbanCard`: `yes`; `broken`, when it names the
/// type and does not meet it; or `no`, when it does not name it.
fn verdict(card: Card) : String = match names(card) {
    false => "no",
    true => match problems(card).size() == 0 {
        true => "yes",
        false => "broken",
    },
}

/// The column a card's frontmatter gives, or `unknown` when it gives none.
fn column_of(card: Card) : String = match card.header.column {
    some(String s) => s,
    _ => "unknown",
}

/// The proposals a card's frontmatter says the issue carries.
fn carried(card: Card) : List<String> = match card.header | validate(LenKanbanCard) {
    ok(issue) => issue.proposals.unwrap_or([]),
    err(_) => [],
}
