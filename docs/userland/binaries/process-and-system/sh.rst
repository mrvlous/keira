.. SPDX-License-Identifier: GPL-2.0-only

sh Canonical Ring 3 Userspace Shell
===================================

The canonical Ring 3 userspace shell executable (``/bin/sh``) provides a freestanding POSIX-compliant command-line environment running unprivileged in Ring 3 userspace.

1. Architectural Purpose
========================

Keira establishes a clear architectural boundary between kernel-space supervisory control and unprivileged userspace application execution:

1. **Ring 3 Privilege Isolation**: Runs entirely in unprivileged Ring 3 with memory paging and system call vector protections, preventing userspace crashes from compromising kernel stability.
2. **POSIX Process Control**: Dispatches executable programs using canonical ``fork()``, ``execve()`` and ``waitpid()`` system calls rather than supervisor-level kernel execution routines.
3. **$PATH Binary Resolution**: Automatically resolves command names without explicit directory paths by searching ``/bin/<cmd>`` and ``/bin/<cmd>.sh`` via the POSIX ``access()`` system call.
4. **Interactive & Non-Interactive Modes**: Provides both an interactive REPL (``keira:<path>#`` for UID 0, ``keira:<path>$`` for non-root UIDs) as the primary user shell upon system boot on ``x86_64`` and non-interactive command string execution via the ``-c`` flag.
5. **Pipelines & Redirection**: Streams standard input and output between processes and files using kernel pipes (``sys_pipe``) and descriptor duplication (``sys_dup2``).

2. Built-in Commands
====================

The userspace shell implements essential built-in commands natively within the binary without spawning sub-processes:

.. list-table::
   :header-rows: 1
   :widths: 10 18 80

   * - Command
     - Usage
     - Description
   * - ``cd``
     - ``cd [dir]``
     - Changes current working directory (defaults to ``/`` if omitted)
   * - ``pwd``
     - ``pwd``
     - Displays the current working directory path
   * - ``echo``
     - ``echo [-n] [args...]``
     - Prints arguments to standard output with variable and parameter expansion
   * - ``export``
     - ``export [VAR=VAL]``
     - Sets and exports an environment variable or displays existing exports
   * - ``unset``
     - ``unset <VAR>``
     - Removes variable from shell symbol table and process environment
   * - ``set``
     - ``set``
     - Lists all active shell variables and their assigned values
   * - ``shift``
     - ``shift [n]``
     - Shifts positional parameters ($1, $2, ...) left by n positions
   * - ``test`` / ``[``
     - ``test EXPR`` / ``[ EXPR ]``
     - Evaluates conditional expressions and returns 0 (true) or 1 (false)
   * - ``source`` / ``.``
     - ``source <file>`` / ``. <file>``
     - Executes script statements inside the current shell context
   * - ``break``
     - ``break``
     - Breaks out of the innermost enclosing for or while loop
   * - ``continue``
     - ``continue``
     - Skips to the next iteration of the enclosing for or while loop
   * - ``return``
     - ``return [code]``
     - Returns from sourced script with specified exit status
   * - ``true`` / ``:``
     - ``true`` / ``:``
     - Null command returning successful exit status 0
   * - ``false``
     - ``false``
     - Null command returning failure exit status 1
   * - ``clear``
     - ``clear``
     - Clears terminal screen via standard ANSI escape codes (``\x1b[2J\x1b[H``)
   * - ``history``
     - ``history``
     - Displays command execution history ring buffer
   * - ``jobs``
     - ``jobs``
     - Lists active background jobs and reaps completed asynchronous processes
   * - ``fg``
     - ``fg [job_id]``
     - Promotes background job to foreground and awaits its synchronous completion
   * - ``bg``
     - ``bg [job_id]``
     - Resumes stopped job or marks job as running in background
   * - ``sh``
     - ``sh``
     - Refreshes interactive shell in place without spawning redundant nested subshells
   * - ``help``
     - ``help``
     - Displays formatted reference manual of shell built-ins and utilities
   * - ``exit``
     - ``exit [code]``
     - Terminates the shell process with the specified exit status

3. Advanced Shell Execution Semantics
=====================================

Starting with Milestone 22, the userspace shell supports UNIX stream operators, command pipelines and conditional chaining:

A. I/O Redirection
------------------

- **Output Redirection (``>``)**: Redirects standard output to a file, truncating existing content or creating the file if absent.

.. code-block:: bash

     echo "kernel milestone 22" > /tmp/output.txt

- **Append Redirection (``>>``)**: Appends standard output to the specified file without overwriting existing data.

.. code-block:: bash

     echo "additional line" >> /tmp/output.txt

- **Input Redirection (``<``)**: Streams file contents into standard input of the command.

.. code-block:: bash

     cat < /tmp/output.txt

B. Pipelines (|)
----------------

- Connects the standard output of the preceding command to the standard input of the succeeding command via an anonymous kernel pipe.

.. code-block:: bash

     echo pipeline_data | cat

C. Conditional Command Chaining
-------------------------------

- **Logical AND (``&&``)**: Executes the succeeding command only if the preceding command exits successfully (status code 0).

.. code-block:: bash

     echo step_one && echo step_two

- **Logical OR (``||``)**: Executes the succeeding command only if the preceding command fails (non-zero exit code).

.. code-block:: bash

     cat /nonexistent || echo "fallback handler"

- **Sequential Execution (``;``)**: Executes multiple commands in succession regardless of return status.

.. code-block:: bash

     pwd ; sysinfo

D. Interactive Line Editing & Command History Navigation
--------------------------------------------------------

- **Arrow Navigation**: Pressing **Up Arrow** (``\x1b[A``) scrolls backwards through previous commands stored in the 32-slot history ring buffer. Pressing **Down Arrow** (``\x1b[B``) scrolls forward or restores the uncommitted draft command line.
- **Raw Mode Line Discipline**: Interactive input uses POSIX ``termios`` raw mode (``~ICANON`` and ``~ECHO``) to process keystrokes, inline backspacing and escape sequences in real time. Canonical terminal mode is automatically restored whenever child processes execute.
- **Session History Inspection**: The ``history`` built-in prints all retained history entries indexed sequentially.

E. Interactive Shell Idempotency & Clean Exit Semantics
-------------------------------------------------------

- **Subshell Nesting Prevention**: When running interactively inside ``/bin/sh``, invoking ``sh`` or ``/bin/sh`` with no arguments does not spawn a redundant child process. The shell resets its exit status and displays a fresh prompt in place without consuming scheduler task slots or memory.
- **Immediate Supervisor Console Return**: Because interactive shells do not nest redundantly when spamming ``sh``, issuing a single ``exit`` command immediately terminates the Ring 3 shell and returns execution directly to the Ring 0 supervisor rescue console.
- **Child Exit Propagation**: If a nested interactive shell process terminates, the parent shell propagates the exit code and terminates synchronously, ensuring operators never encounter trapped subshell loops.

F. Background Jobs (&) and Terminal Job Control
-----------------------------------------------

- **Background Dispatch (``&``)**: Appending ``&`` to a command detaches the process into its own process group via ``setpgid()`` and returns immediately to the prompt without waiting.
- **Job Table Tracking**: The shell tracks background processes in a 32-slot job table, recording their PID, PGID and execution status.
- **Asynchronous Child Reaping**: Before displaying each prompt or advancing command streams, the shell reaps terminated background tasks using non-blocking ``waitpid(-1, &status, WNOHANG)``, printing completion notifications (``[<id>]+ Done <cmd>``).
- **Builtins (``jobs``, ``fg``, ``bg``)**: ``jobs`` lists active tasks, ``fg`` brings a background job to the foreground awaiting its completion and ``bg`` resumes background execution.

.. code-block:: bash

   keira:/# sleep 5 &
   [1] 4
   keira:/# jobs
   [1]+  Running                 sleep 5 &
   keira:/# fg 1
   sleep 5 &
   keira:/#

4. Shell Scripting Language Engine
==================================

Starting with Milestone 61, ``sh`` provides a structured POSIX shell scripting language interpreter:

A. Parameter & Variable Expansion
---------------------------------

- **Local & Exported Variables**: Set variables using ``VAR=value`` or ``export VAR=value``. Access values via ``$VAR`` or ``${VAR}``.
- **Special Status Variables**:
  - ``$?``: Exit status of the most recently executed command or pipeline.
  - ``$$``: Process ID of the active shell instance.
  - ``$#``: Number of positional arguments passed to the script.
  - ``$0``: Invocation name or script path.
  - ``$1`` .. ``$9``: Positional arguments.
  - ``$*``: Concatenation of all positional parameters.
- **Quoting Semantics**: Single quotes (``'...'``) preserve literal contents without expansion. Double quotes (``"..."``) allow variable expansion while preserving whitespace.

B. Conditional Branching (if-then-elif-else-fi)
-----------------------------------------------

Supports multi-branch conditional execution:

.. code-block:: bash

   if [ -f /etc/hostname ]; then
       echo "Host configuration found"
   elif [ -d /etc ]; then
       echo "Directory exists"
   else
       echo "Missing configuration"
   fi

C. Iterative Loops (for & while)
--------------------------------

Supports iterative execution over word lists or dynamic condition expressions:

.. code-block:: bash

   # Iterating over words:
   for service in network filesystem scheduler; do
       echo "Initializing $service..."
   done

   # Condition-driven loop:
   COUNT=3
   while [ $COUNT -gt 0 ]; do
       echo "Ticking: $COUNT"
       COUNT=0
   done

D. Multiline Block Parsing & Secondary Prompt
---------------------------------------------

In interactive mode, when a compound statement block begins (e.g. ``for``, ``if`` or ``while``), the shell displays the secondary prompt ``>`` (POSIX ``PS2``) until the matching terminator (``done`` or ``fi``) completes the block.

5. Invocation & Execution Examples
==================================

Supervisor Command Bridge (sh)
------------------------------

The Ring 0 supervisor console provides a built-in ``sh`` command to enter ``/bin/sh``; use ``run /bin/sh`` to forward arguments or scripts directly:

.. code-block:: bash

   # Non-interactive command string execution from Ring 0 or inside Ring 3:
   ring0@keira:/# run /bin/sh -c "echo hello_userspace_shell"
   hello_userspace_shell

   # I/O redirection inside /bin/sh:
   keira:/$ echo m22_success > /tmp/out.txt
   keira:/$ cat /tmp/out.txt
   m22_success

   # Conditional chaining inside /bin/sh:
   keira:/$ echo chain_one && echo chain_two
   chain_one
   chain_two

   # Pipelines inside /bin/sh:
   keira:/$ echo streamed_line | cat
   streamed_line

   # Executing shell scripts:
   ring0@keira:/# run /bin/sh /etc/init.sh
   [KFS] Initializing userland system environment...
   /
   [SYSINFO] Keira System Telemetry & Hardware Report
   ...
   [KFS] System initialization sequence completed.

Direct $PATH & Shebang Script Execution
---------------------------------------

Users can invoke ``sh`` directly from the supervisor prompt to enter ``/bin/sh``, pass arguments with ``run /bin/sh`` or execute ``.sh`` scripts via shebang inside ``/bin/sh``:

.. code-block:: bash

   # Direct binary execution with arguments:
   ring0@keira:/# run /bin/sh -c 'echo "Keira Standalone Userspace Shell (sh v0.12.0)"'
   Keira Standalone Userspace Shell (sh v0.12.0)

   # Direct shebang script execution:
   keira:/# /etc/init.sh
   [KFS] Initializing userland system environment...
   /
   Keira Kernel Ring 3 System Information:
     Architecture: x86_64
     Kernel: Keira Monolithic
   [KFS] System initialization sequence completed.

6. Technical Specifications
===========================

- **Source Path**: ``userland/shell/sh.c``
- **Binary Location**: ``/bin/sh``
- **Privilege Level**: Ring 3 unprivileged
- **Dependencies**: Freestanding ``libc.a`` (``<stdio.h>``, ``<stdlib.h>``, ``<string.h>``, ``<unistd.h>``, ``<sys/stat.h>``, ``<sys/wait.h>``)
- **System Calls**: ``sys_open``, ``sys_close``, ``sys_read``, ``sys_write``, ``sys_pipe``, ``sys_dup2``, ``sys_fork``, ``sys_execve``, ``sys_waitpid``, ``sys_setpgid``, ``sys_getpgrp``, ``sys_getpgid``, ``sys_setsid``, ``sys_chdir``, ``sys_getcwd`` and ``sys_exit``
- **Script Engine**: Supports ``#!/bin/sh`` shebang headers, ``#`` comment filtering, parameter expansion, test conditions, compound control flow statements (if, for, while) and multiline block parsing
