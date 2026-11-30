.. SPDX-License-Identifier: GPL-2.0-only

KCC Recursive Descent Parser & AST
==================================

Grammar Parsing Strategy
------------------------

The parser in ``userland/toolchain/kcc/parser/`` uses a predictive recursive descent grammar evaluator without requiring external parser generator tools (such as Yacc or Bison):

Expression Evaluation & Precedence
----------------------------------

Expressions are parsed according to standard C operator precedence:

1. **Primary Expressions**: Variables, numeric literals, string constants and parenthesized expressions.
2. **Postfix Expressions**: Array indexing (``a[i]``), function calls (``f(x)``) and post-increment/decrement (``i++``, ``i--``).
3. **Unary Operations**: Logical NOT (``!``), bitwise NOT (``~``), unary minus (``-``), address-of (``&``), pointer dereference (``*``) and pre-increment/decrement.
4. **Binary Arithmetic & Logic**: Multiplicative, additive, shift, relational, equality, bitwise and short-circuit logical operators (``&&``, ``||``).
5. **Assignment Expressions**: Direct and compound assignments (``=``, ``+=``, ``-=``, ``*=``, ``/=``).
