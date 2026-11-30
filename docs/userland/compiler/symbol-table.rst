.. SPDX-License-Identifier: GPL-2.0-only

KCC Symbol Table & Scope Management
===================================

Scope Architecture
------------------

The symbol table in ``userland/toolchain/kcc/symbols/`` tracks identifier bindings, data types and memory offsets across compilation scopes:

Scope Levels
------------

* **Global Scope**: Global variable definitions and function prototypes. Global symbols are assigned virtual addresses within the output binary's data segment.
* **Local Scope**: Stack-allocated local variables and function parameters. Local symbols are assigned negative offsets relative to the base pointer (``RBP`` / ``EBP``).
* **Control Scopes**: Tracks nested loops (``while``, ``do-while``, ``for``) and switch statements to resolve branch targets for ``break`` and ``continue`` statements.
