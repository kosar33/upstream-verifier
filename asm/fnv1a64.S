/*
 * =====================================================================================================================
 * Copyright (c) 2026 Ilya <kosar.corp@gmail.com>
 * SPDX-License-Identifier: AGPL-3.0-only
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU Affero General Public License as published by
 * the Free Software Foundation, version 3.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU Affero General Public License for more details.
 *
 * You should have received a copy of the GNU Affero General Public License
 * along with this program.  If not, see <https://www.gnu.org/licenses/>.
 * =====================================================================================================================
 */

/*
 * FNV-1a 64-bit checksum, System V AMD64 ABI.
 *
 *   uint64_t fnv1a64(const uint8_t *data, size_t len);
 *
 * rdi = data, rsi = len, rax = result. Callee-saved registers are untouched.
 * The implementation is deliberately small and is checked against known
 * vectors and a Rust reference in the test suite.
 */
    .text
    .globl fnv1a64
    .type fnv1a64, @function
fnv1a64:
    movabs $14695981039346656037, %rax
    testq %rsi, %rsi
    je .Ldone
.Lloop:
    movzbl (%rdi), %ecx
    xorq %rcx, %rax
    movabs $1099511628211, %rdx
    imulq %rdx, %rax
    incq %rdi
    decq %rsi
    jne .Lloop
.Ldone:
    ret
    .size fnv1a64, .-fnv1a64

    .section .note.GNU-stack,"",@progbits
