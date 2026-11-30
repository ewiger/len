"""A Pygments lexer for LEN source, registered as `len`, and the MkDocs hook
that makes it known to the build.

A code sample marked ```` ```len ```` is coloured on the site. The lexer is a
highlighter, not a parser: it marks the words LEN reserves, names that start
with a capital, comments, strings and numbers, and it accepts text the checker
would reject. The body of a `define` or a `formal` is written in another
language, which this lexer does not know; it is coloured by the same rules.

`mkdocs.yml` lists this file under `hooks`. Loading it puts the lexer in
Pygments' table, so no package has to be installed.
"""

from __future__ import annotations

import sys
from pathlib import Path

from pygments.lexer import RegexLexer, words
from pygments.lexers import _mapping
from pygments.token import (
    Comment,
    Keyword,
    Name,
    Number,
    Operator,
    Punctuation,
    String,
    Text,
)

__all__ = ["LenLexer"]

#: What is declared, and the words inside a declaration.
_DECLARE = (
    "module", "import", "from", "as", "except", "private", "internal",
    "type", "const", "rel", "form", "fact", "claim", "rule", "query",
    "context", "define", "formal", "assume", "model", "goal",
    "evidence", "method", "policy", "card",
)

#: The fields of a context and of an obligation.
_FIELDS = (
    "logic", "truth", "semantics", "use", "facts", "code", "toolchain",
    "crates", "surface", "needs", "in", "for", "against", "using",
    "backend", "reason", "source", "observed", "input", "output",
    "implementation",
)

#: Work that is wanted and has not happened.
_WORK = (
    "prove", "disprove", "evaluate", "justify", "conclude", "implement",
    "derive", "verify", "validate", "observe", "accept", "reject", "retract",
    "challenge", "review", "revise", "resolve",
)

#: Words of the logics whose bodies appear in the examples.
_LOGIC = ("forall", "exists", "implies", "iff", "and", "or", "not")

#: The values a field can take that LEN itself names.
_VALUES = (
    "boolean", "four_valued", "witnessed", "horn", "fol", "belnap",
    "least_fixed_point", "true", "false", "both", "neither", "all",
)


class LenLexer(RegexLexer):
    name = "LEN"
    aliases = ["len"]
    filenames = ["*.len"]
    mimetypes = ["text/x-len"]

    tokens = {
        "root": [
            (r"//[^\n]*", Comment.Single),
            (r'"(\\.|[^"\\\n])*"', String.Double),
            (words(_DECLARE, prefix=r"\b", suffix=r"\b"), Keyword.Declaration),
            (words(_WORK, prefix=r"\b", suffix=r"\b"), Keyword),
            (words(_FIELDS, prefix=r"\b", suffix=r"\b"), Keyword.Pseudo),
            (words(_LOGIC, prefix=r"\b", suffix=r"\b"), Operator.Word),
            (words(_VALUES, prefix=r"\b", suffix=r"\b"), Keyword.Constant),
            (r"\b[A-Z][A-Za-z0-9_]*\b", Name.Class),
            (r"\b[a-z_][A-Za-z0-9_]*(?=\()", Name.Function),
            (r"\b[a-z_][A-Za-z0-9_]*\b", Name),
            (r"\b\d+(\.\d+)?\b", Number),
            (r":-|->|=>|[=*?<>!+\-/|&]", Operator),
            (r"[{}()\[\],.:;]", Punctuation),
            (r"\s+", Text),
            (r".", Text),
        ],
    }


def _register() -> None:
    here = str(Path(__file__).resolve().parent)
    if here not in sys.path:
        sys.path.insert(0, here)
    _mapping.LEXERS["LenLexer"] = (
        "len_lexer",
        LenLexer.name,
        tuple(LenLexer.aliases),
        tuple(LenLexer.filenames),
        tuple(LenLexer.mimetypes),
    )


_register()


def on_config(config):
    """The hook MkDocs calls. Registration happened when this file loaded."""
    _register()
    return config
