/* SPDX-License-Identifier: MIT OR AGPL-3.0-or-later */
/*
 * The mark: which keyboard an event came from, in 32 bits.
 *
 *   31            16 15             0
 *  +----------------+----------------+
 *  |  0x4B58 ("KX") | number 1..65535|
 *  +----------------+----------------+
 *
 * The highest bit is 0, so the value is the same whether Windows widens it to
 * 64 bits with or without a sign. Pen and touch use 0xFF5157xx.
 *
 * Plain C without Windows, so it is tested on Linux. keyrx reads marks with
 * the same rules; test/mark-vectors.list holds both sides to them.
 */
#ifndef KEYRX_MARK_H
#define KEYRX_MARK_H

#define KEYRX_MARK_TAG 0x4B580000u
#define KEYRX_MARK_TAG_BITS 0xFFFF0000u
#define KEYRX_LAST_NUMBER 0xFFFFu

/* The number after `last`, or 0 when all are used. */
static __inline unsigned int KeyrxNextNumber(unsigned int last)
{
    return last < KEYRX_LAST_NUMBER ? last + 1u : 0u;
}

/* The mark of a number, or 0 for a number that does not exist. */
static __inline unsigned int KeyrxMarkOf(unsigned int number)
{
    return number >= 1u && number <= KEYRX_LAST_NUMBER ? KEYRX_MARK_TAG | number : 0u;
}

/* The number in the hook's dwExtraInfo, or 0 when it is not our mark. */
static __inline unsigned int KeyrxNumberIn(unsigned long long extra)
{
    return (extra >> 32) == 0u && ((unsigned int)extra & KEYRX_MARK_TAG_BITS) == KEYRX_MARK_TAG
               ? (unsigned int)extra & KEYRX_LAST_NUMBER
               : 0u;
}

/* What to write into an event that carries `present`. A value that somebody
 * else wrote stays: keyrx then sees no mark, and says so. A value with our tag
 * is ours to replace: the event was offered twice, or our name stands twice in
 * UpperFilters. The upper copy writes last, in the events and in the interface. */
static __inline unsigned int KeyrxMarkOver(unsigned int present, unsigned int mark)
{
    return present == 0u || (present & KEYRX_MARK_TAG_BITS) == KEYRX_MARK_TAG ? mark : present;
}

#endif
