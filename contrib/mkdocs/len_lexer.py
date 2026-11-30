"""A Pygments lexer for LEN source, registered as `len`, and the MkDocs hook
that makes it known to the build.

A code sample marked ```` ```len ```` is coloured on the site. The lexer is a
highlighter, not a parser: it marks the words LEN reserves, names that start
with a capital, comments, strings and numbers, and it accepts text the checker
would reject. Native representations are ordinary strings; their contents are not LEN grammar.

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
    "type", "const", "rel", "fn", "decl", "form", "fact", "rule", "query",
    "claim", "goal",
)
_INTRINSICS = ("ClaimRef", "RuleRef", "TypeRef", "GoalRef", "RelationRef",
               "Rel", "Fn", "String", "Integer", "Boolean")
_LOGIC = ("implies", "and", "or", "not", "forall", "exists")
_VALUES = ("true", "false")


class LenLexer(RegexLexer):
    name = "LEN"
    aliases = ["len"]
    filenames = ["*.len"]
    mimetypes = ["text/x-len"]

    tokens = {
        "root": [
            (r"///[^\n]*", Comment.Special),
            (r"//[^\n]*", Comment.Single),
            (r'"(\\.|[^"\\\n])*"', String.Double),
            (r"\?-", Keyword.Declaration),
            (words(_DECLARE, prefix=r"\b", suffix=r"\b"), Keyword.Declaration),
            (words(_INTRINSICS, prefix=r"\b", suffix=r"\b"), Keyword.Type),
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
