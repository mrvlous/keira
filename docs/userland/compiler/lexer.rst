.. SPDX-License-Identifier: GPL-2.0-only

KCC Lexical Scanner & Tokenization
==================================

Lexer Architecture
------------------

The lexical analyzer in ``userland/toolchain/kcc/lexer/`` translates preprocessed source streams into discrete language tokens:

Recognized Token Classes
------------------------

1. **Keywords**: Reserved C syntax identifiers (``int``, ``char``, ``void``, ``if``, ``else``, ``while``, ``for``, ``do``, ``return``, ``break``, ``continue``, ``switch``, ``case``, ``sizeof``).
2. **Identifiers**: Alpha-numeric variable, function and type names.
3. **Numeric Literals**: Decimal integers, octal (``0...``) and hexadecimal constants (``0x...``).
4. **String & Character Literals**: Quoted text with escape sequence resolution (``\n``, ``\t``, ``\0``, ``\\``, ``\"``).
5. **Operators & Punctuators**: Arithmetic, logical, bitwise, assignment (``+=``, ``-=``, ``++``, ``--``) and grouping punctuation.
