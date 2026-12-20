#define _POSIX_C_SOURCE 200809L
#include "tinyexpr.h"

#include <inttypes.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static double x, y, f, test, extra;
static double sum0(void) { return 6; }
static double sum1(double a) { return a * 2; }
static double sum2(double a, double b) { return a + b; }
static double sum3(double a, double b, double c) { return a + b + c; }
static double sum4(double a, double b, double c, double d) { return a + b + c + d; }
static double sum5(double a, double b, double c, double d, double e) { return a + b + c + d + e; }
static double sum6(double a, double b, double c, double d, double e, double f) { return a + b + c + d + e + f; }
static double sum7(double a, double b, double c, double d, double e, double f, double g) { return a + b + c + d + e + f + g; }
static double pure1(double a) { return a + .5; }
static double c0(void *context) { return *(double *)context + 6; }
static double c1(void *context, double a) { return *(double *)context + a * 2; }
static double c2(void *context, double a, double b) { return *(double *)context + a + b; }
static double cell(void *context, double a) { return ((double *)context)[(int)a]; }

static int hex_digit(char c) { return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1; }
static char *decode(char *line) {
    size_t digits = strlen(line), i, length; char *out;
    if (!strcmp(line, "-")) digits = 0;
    if (digits % 2) return NULL;
    length = digits / 2; out = (char *)malloc(length + 1); if (!out) return NULL;
    for (i = 0; i < length; ++i) {
        int hi = hex_digit(line[i * 2]), lo = hex_digit(line[i * 2 + 1]);
        if (hi < 0 || lo < 0) { free(out); return NULL; }
        out[i] = (char)((hi << 4) | lo);
    }
    out[length] = 0; return out;
}
static void print_result(double value) {
    if (isnan(value)) { putchar('N'); return; }
    uint64_t bits; memcpy(&bits, &value, sizeof(bits)); printf("%016" PRIx64, bits);
}
static void output(int error, const te_expr *root, double first, double second) {
    printf("O %d %d ", error, root && root->type == 1 ? 1 : 0);
    print_result(first); putchar(' '); print_result(second); putchar('\n');
}
int main(int argc, char **argv) {
    char *line = NULL; size_t cap = 0; ssize_t got;
    int variables;
    double cells[] = {5, 6, 7, 8, 9};
    te_variable lookup[] = {
        {"x", &x, 0, 0}, {"y", &y, 0, 0}, {"f", &f, 0, 0}, {"te_st", &test, 0, 0},
        {"sum0", sum0, TE_FUNCTION0, 0}, {"sum1", sum1, TE_FUNCTION1, 0},
        {"sum2", sum2, TE_FUNCTION2, 0}, {"sum3", sum3, TE_FUNCTION3, 0},
        {"sum4", sum4, TE_FUNCTION4, 0}, {"sum5", sum5, TE_FUNCTION5, 0},
        {"sum6", sum6, TE_FUNCTION6, 0}, {"sum7", sum7, TE_FUNCTION7, 0},
        {"pure1", pure1, TE_FUNCTION1 | TE_FLAG_PURE, 0},
        {"impure1", pure1, TE_FUNCTION1, 0},
        {"c0", c0, TE_CLOSURE0, &extra}, {"c1", c1, TE_CLOSURE1, &extra},
        {"c2", c2, TE_CLOSURE2, &extra}, {"cell", cell, TE_CLOSURE1, cells},
    };
    if (argc != 2) return 2;
    setvbuf(stdout, NULL, _IOLBF, 0);
    variables = strcmp(argv[1], "vars") == 0;
    if (!variables && strcmp(argv[1], "interp") != 0) return 2;
    while ((got = getline(&line, &cap, stdin)) >= 0) {
        char *expression; int error = 0; te_expr *root; double first = NAN, second = NAN;
        while (got > 0 && (line[got - 1] == '\n' || line[got - 1] == '\r')) line[--got] = 0;
        expression = decode(line); if (!expression) { free(line); return 3; }
        x = 2; y = 3; f = 5; test = 0; extra = 0;
        root = te_compile(expression, variables ? lookup : NULL, variables ? sizeof(lookup) / sizeof(lookup[0]) : 0, &error);
        if (root) {
            first = te_eval(root);
            if (variables) { x = 4; test = 4; extra = 10; second = te_eval(root); }
            else second = first;
        }
        output(error, root, first, second);
        te_free(root); free(expression);
    }
    free(line); return ferror(stdin) ? 4 : 0;
}
