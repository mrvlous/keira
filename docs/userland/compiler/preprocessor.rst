.. SPDX-License-Identifier: GPL-2.0-only

KCC Preprocessor Architecture & Directives
==========================================

Preprocessor Overview
---------------------

The preprocessor in ``userland/toolchain/kcc/preproc/`` processes raw C source files prior to lexical analysis, evaluating conditional compilation directives and expanding macro symbols:

Directives & Supported Semantics
--------------------------------

* ``#include <header.h>`` / ``#include "header.h"``: Recursively includes header files from system search paths (``/include/``, ``/include/sys/``) or local working directories.
* ``#define NAME VALUE``: Registers object-like and function-like replacement macros within the internal symbol table.
* ``#ifdef NAME`` / ``#ifndef NAME``: Evaluates conditional compilation guards based on macro definition state.
* ``#else`` / ``#endif``: Terminates or branches conditional blocks.
* ``#pragma once``: Prevents redundant header re-inclusion across multi-file translation units.
