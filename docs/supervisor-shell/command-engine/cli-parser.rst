.. SPDX-License-Identifier: GPL-2.0-only

Supervisor Shell Command Line Parser
====================================

Command Processing Architecture
-------------------------------

The diagnostic supervisor console in ``crates/shell/src/args/parser.rs`` and ``crates/shell/src/executor/`` parses raw terminal input into tokenized commands and argument iterators for all 41 built-in supervisor commands (61 invocations with aliases).

Parsing & Quoting Rules
-----------------------

1. **Whitespace Splitting**: Arguments are split on consecutive ASCII spaces and tab characters outside quoted strings.
2. **Quote Normalization**: Arguments enclosed in double quotes (``"..."``) preserve internal spaces and special characters.
3. **Alias Resolution**: Command tokens are compared against the built-in alias dictionary (e.g. ``mem`` resolves to ``memory``, ``dmesg`` resolves to ``syslog``, ``mitigations`` resolves to ``secinfo``).
4. **Execution Dispatch**: Validated command tokens dispatch to handler functions receiving ``&mut core::str::SplitWhitespace`` (parsed cleanly via ``CliArgs::parse(parts)``).
