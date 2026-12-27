#define _POSIX_C_SOURCE 200809L
#include "tinyexpr.h"

#include <inttypes.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static double x, y, f, test, extra;
static double ex_x, ex_y, ex_z, ex_negz, ex_frac, ex_big, ex_nanv, ex_infv, ex_ninfv;
static double ex_extra;
static double ex_const = 3.25;
static double sh_pi, sh_e;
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

static double ext_f0(void) { return 1.5; }
static double ext_f1(double a) { return a * 2.5 + 0.25; }
static double ext_f2(double a, double b) { return (a + b) * 1.5; }
static double ext_f3(double a, double b, double c) { return a + b + c; }
static double ext_f4(double a, double b, double c, double d) { return a + b + c + d; }
static double ext_f5(double a, double b, double c, double d, double e) { return a + b + c + d + e; }
static double ext_f6(double a, double b, double c, double d, double e, double f) { return a + b + c + d + e + f; }
static double ext_f7(double a, double b, double c, double d, double e, double f, double g) { return a + b + c + d + e + f + g; }

static double ext_c0(void *ctx) { return *(double *)ctx + 1.5; }
static double ext_c1(void *ctx, double a) { return *(double *)ctx + a * 2.0; }
static double ext_c2(void *ctx, double a, double b) { return *(double *)ctx + a + b; }
static double ext_c3(void *ctx, double a, double b, double c) { return *(double *)ctx + a + b + c; }
static double ext_c4(void *ctx, double a, double b, double c, double d) { return *(double *)ctx + a + b + c + d; }
static double ext_c5(void *ctx, double a, double b, double c, double d, double e) { return *(double *)ctx + a + b + c + d + e; }
static double ext_c6(void *ctx, double a, double b, double c, double d, double e, double f) { return *(double *)ctx + a + b + c + d + e + f; }
static double ext_c7(void *ctx, double a, double b, double c, double d, double e, double f, double g) { return *(double *)ctx + a + b + c + d + e + f + g; }

static double sh_sin(double a) { return a + 100.0; }
static double sh_log(double a) { return a * 3.0; }
static double sh_pow(double a, double b) { return a - b; }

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
    int mode = 0; /* 0=interp, 1=vars, 2=te_interp, 3=vars_ext, 4=shadow */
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
    te_variable ext_lookup[] = {
        {"x", &ex_x, 0, 0}, {"y", &ex_y, 0, 0}, {"z", &ex_z, 0, 0},
        {"negz", &ex_negz, 0, 0}, {"frac", &ex_frac, 0, 0}, {"big", &ex_big, 0, 0},
        {"nanv", &ex_nanv, 0, 0}, {"infv", &ex_infv, 0, 0}, {"ninfv", &ex_ninfv, 0, 0},
        {"f0", ext_f0, TE_FUNCTION0, 0}, {"f1", ext_f1, TE_FUNCTION1, 0},
        {"f2", ext_f2, TE_FUNCTION2, 0}, {"f3", ext_f3, TE_FUNCTION3, 0},
        {"f4", ext_f4, TE_FUNCTION4, 0}, {"f5", ext_f5, TE_FUNCTION5, 0},
        {"f6", ext_f6, TE_FUNCTION6, 0}, {"f7", ext_f7, TE_FUNCTION7, 0},
        {"pf0", ext_f0, TE_FUNCTION0 | TE_FLAG_PURE, 0},
        {"pf1", ext_f1, TE_FUNCTION1 | TE_FLAG_PURE, 0},
        {"pf2", ext_f2, TE_FUNCTION2 | TE_FLAG_PURE, 0},
        {"pf3", ext_f3, TE_FUNCTION3 | TE_FLAG_PURE, 0},
        {"pf4", ext_f4, TE_FUNCTION4 | TE_FLAG_PURE, 0},
        {"pf5", ext_f5, TE_FUNCTION5 | TE_FLAG_PURE, 0},
        {"pf6", ext_f6, TE_FUNCTION6 | TE_FLAG_PURE, 0},
        {"pf7", ext_f7, TE_FUNCTION7 | TE_FLAG_PURE, 0},
        {"cl0", ext_c0, TE_CLOSURE0, &ex_extra},
        {"cl1", ext_c1, TE_CLOSURE1, &ex_extra},
        {"cl2", ext_c2, TE_CLOSURE2, &ex_extra},
        {"cl3", ext_c3, TE_CLOSURE3, &ex_extra},
        {"cl4", ext_c4, TE_CLOSURE4, &ex_extra},
        {"cl5", ext_c5, TE_CLOSURE5, &ex_extra},
        {"cl6", ext_c6, TE_CLOSURE6, &ex_extra},
        {"cl7", ext_c7, TE_CLOSURE7, &ex_extra},
        {"pcl0", ext_c0, TE_CLOSURE0 | TE_FLAG_PURE, &ex_const},
        {"pcl1", ext_c1, TE_CLOSURE1 | TE_FLAG_PURE, &ex_const},
        {"pcl2", ext_c2, TE_CLOSURE2 | TE_FLAG_PURE, &ex_const},
        {"pcl3", ext_c3, TE_CLOSURE3 | TE_FLAG_PURE, &ex_const},
        {"pcl4", ext_c4, TE_CLOSURE4 | TE_FLAG_PURE, &ex_const},
        {"pcl5", ext_c5, TE_CLOSURE5 | TE_FLAG_PURE, &ex_const},
        {"pcl6", ext_c6, TE_CLOSURE6 | TE_FLAG_PURE, &ex_const},
        {"pcl7", ext_c7, TE_CLOSURE7 | TE_FLAG_PURE, &ex_const},
    };
    te_variable shadow_lookup[] = {
        {"pi", &sh_pi, 0, 0},
        {"e", &sh_e, 0, 0},
        {"sin", sh_sin, TE_FUNCTION1, 0},
        {"log", sh_log, TE_FUNCTION1 | TE_FLAG_PURE, 0},
        {"pow", sh_pow, TE_FUNCTION2 | TE_FLAG_PURE, 0},
    };
    if (argc != 2) return 2;
    setvbuf(stdout, NULL, _IOLBF, 0);
    if (strcmp(argv[1], "interp") == 0) mode = 0;
    else if (strcmp(argv[1], "vars") == 0) mode = 1;
    else if (strcmp(argv[1], "te_interp") == 0) mode = 2;
    else if (strcmp(argv[1], "vars_ext") == 0) mode = 3;
    else if (strcmp(argv[1], "shadow") == 0) mode = 4;
    else return 2;
    while ((got = getline(&line, &cap, stdin)) >= 0) {
        char *expression; int error = 0; te_expr *root = NULL; double first = NAN, second = NAN;
        while (got > 0 && (line[got - 1] == '\n' || line[got - 1] == '\r')) line[--got] = 0;
        expression = decode(line); if (!expression) { free(line); return 3; }
        if (mode == 2) {
            first = te_interp(expression, &error);
            second = first;
            output(error, NULL, first, second);
        } else {
            const te_variable *vars = NULL;
            int nvars = 0;
            if (mode == 1) {
                x = 2; y = 3; f = 5; test = 0; extra = 0;
                vars = lookup; nvars = (int)(sizeof(lookup) / sizeof(lookup[0]));
            } else if (mode == 3) {
                ex_x = 2.0; ex_y = -3.5; ex_z = 0.0; ex_negz = -0.0;
                ex_frac = 0.25; ex_big = 4294967295.0;
                ex_nanv = NAN; ex_infv = INFINITY; ex_ninfv = -INFINITY;
                ex_extra = 0.5;
                vars = ext_lookup; nvars = (int)(sizeof(ext_lookup) / sizeof(ext_lookup[0]));
            } else if (mode == 4) {
                sh_pi = 10.0; sh_e = -2.0;
                vars = shadow_lookup; nvars = (int)(sizeof(shadow_lookup) / sizeof(shadow_lookup[0]));
            }
            root = te_compile(expression, vars, nvars, &error);
            if (root) {
                first = te_eval(root);
                if (mode == 1) {
                    x = 4; test = 4; extra = 10;
                    second = te_eval(root);
                } else if (mode == 3) {
                    ex_x = -4.25; ex_y = 0.0; ex_z = -0.0; ex_negz = 5.0;
                    ex_frac = -1.75; ex_big = 20.0;
                    ex_nanv = 1.5; ex_infv = -INFINITY; ex_ninfv = NAN;
                    ex_extra = -7.25;
                    second = te_eval(root);
                } else if (mode == 4) {
                    sh_pi = 20.0; sh_e = 3.0;
                    second = te_eval(root);
                } else {
                    second = first;
                }
            }
            output(error, root, first, second);
            te_free(root);
        }
        free(expression);
    }
    free(line); return ferror(stdin) ? 4 : 0;
}
