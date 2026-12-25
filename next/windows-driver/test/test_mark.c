/* SPDX-License-Identifier: MIT OR AGPL-3.0-or-later */
/* Holds keyrx_mark.h to mark-vectors.list. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../keyrx_mark.h"

int main(int argc, char **argv)
{
    char line[200], kind[8], a[32], b[32], c[32];
    int number = 0, checked = 0, wrong = 0;
    FILE *file = argc == 2 ? fopen(argv[1], "r") : NULL;

    if (file == NULL) {
        return 2;
    }
    while (fgets(line, sizeof(line), file) != NULL) {
        unsigned long long x, y, got, want;
        int words = sscanf(line, "%7s %31s %31s %31s", kind, a, b, c);

        number++;
        if (words < 1 || kind[0] == '#') {
            continue;
        }
        if (words != (strcmp(kind, "over") == 0 ? 4 : 3)) {
            return 2;
        }
        x = strtoull(a, NULL, 0);
        y = strtoull(b, NULL, 0);
        want = words == 4 ? strtoull(c, NULL, 0) : y;
        if (strcmp(kind, "mark") == 0) {
            got = KeyrxMarkOf((unsigned int)x);
        } else if (strcmp(kind, "read") == 0) {
            got = KeyrxNumberIn(x);
        } else if (strcmp(kind, "over") == 0) {
            got = KeyrxMarkOver((unsigned int)x, (unsigned int)y);
        } else if (strcmp(kind, "next") == 0) {
            got = KeyrxNextNumber((unsigned int)x);
        } else {
            return 2;
        }
        checked++;
        if (got != want) {
            printf("line %d: got 0x%llX, wanted 0x%llX\n", number, got, want);
            wrong++;
        }
    }
    fclose(file);
    printf("C: %d vectors, %d wrong\n", checked, wrong);
    return checked < 30 || wrong != 0;
}
