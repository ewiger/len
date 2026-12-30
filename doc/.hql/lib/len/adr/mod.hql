/// The proposals' type: what makes a card of the vault a decision record,
/// read from its frontmatter.
module len.adr

import core
import doc

/// Where a record stands, and what that means.
type AdrStatus = {
    name        : String
    description : String
    built       : String
}

/// The statuses of a record. This is the one place they are listed. `built`
/// says how far a record with the status is implemented.
fn adr_statuses() : List<AdrStatus> = [
    AdrStatus(name = "drafted", description = "Written, not yet decided.", built = "no"),
    AdrStatus(name = "rejected", description = "Decided against.", built = "no"),
    AdrStatus(name = "accepted", description = "Decided for, nothing of it built.", built = "no"),
    AdrStatus(name = "implemented in part", description = "Accepted, and some of it built.", built = "partially"),
    AdrStatus(name = "implemented", description = "Accepted, and all of it built.", built = "yes"),
    AdrStatus(name = "superseded", description = "Implemented, at least in part, and then replaced by another proposal.", built = "yes"),
    AdrStatus(name = "outdated", description = "Replaced by another proposal before any of it was built.", built = "no"),
]

/// The names of the statuses.
fn statuses() : List<String> = adr_statuses() | map(s => s.name) | List

/// The name of a status.
trait Status : Validator { }

impl Status for String {
    fn validate(self) : Bool = statuses().contains(self)
}

/// The frontmatter of a proposal.
///
/// The type is open: a card may carry other fields. `type: LenAdrCard` names
/// the type, and the rules are what a card that names it has to meet. Read it
/// with `validate(LenAdrCard)`, or with `verdict` below: a type pattern in a
/// `match` checks the fields and not the rules.
///
/// The fields that name other records hold their identifiers, such as
/// `LEN-0003`, and `issues` holds the names of issue cards.
type LenAdrCard : DataContract = {
    type                   : String
    status                 : Status
    created                : Date
    source?                : String
    depends_on?            : List<String>
    extended_by?           : List<String>
    supersedes_in_part?    : List<String>
    superseded_in_part_by? : List<String>
    superseded_by?         : List<String>
    issues?                : List<String>

    require type == "LenAdrCard" as names_the_type
    require status == "superseded" => superseded_by? as superseded_names_its_successor
    require status == "outdated" => superseded_by? as outdated_names_its_successor
}

/// Whether a card says it is a proposal, true or not.
fn names(card: Card) : Bool = card.header.type == "LenAdrCard"

/// Everything that keeps a card from being a `LenAdrCard`, in words. Empty
/// for a card that is one.
fn problems(card: Card) : List<String> =
    match card.header | validate(LenAdrCard) {
        ok(_) => [],
        err(e) => e.violations | map(v => v.message) | List,
    }

/// Whether a card is a `LenAdrCard`: `yes`; `broken`, when it names the type
/// and does not meet it; or `no`, when it does not name it.
fn verdict(card: Card) : String = match names(card) {
    false => "no",
    true => match problems(card).size() == 0 {
        true => "yes",
        false => "broken",
    },
}

/// The status a card's frontmatter gives, or `unknown` when it gives none.
fn status_of(card: Card) : String = match card.header.status {
    some(String s) => s,
    _ => "unknown",
}

/// How far a status says a proposal is implemented: `yes`, `partially` or
/// `no`, or `invalid` for a status outside the list.
fn implemented_of(status: String) : String =
    adr_statuses()
    | filter(s => s.name == status)
    | map(s => s.built)
    | first
    | unwrap_or("invalid")
