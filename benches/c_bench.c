#define _POSIX_C_SOURCE 200809L
#include "tinyexpr.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static volatile uint64_t checksum;
static double x, y;
static double now_seconds(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static char *read_expression(const char *path) {
    FILE *file = fopen(path, "rb"); long length; char *text;
    if (!file) return NULL;
    if (fseek(file, 0, SEEK_END)) return NULL;
    length = ftell(file);
    if (fseek(file, 0, SEEK_SET)) return NULL;
    text = malloc((size_t)length + 1);
    if (!text) return NULL;
    if (fread(text, 1, (size_t)length, file) != (size_t)length) return NULL;
    text[length] = 0; fclose(file); return text;
}
static uint64_t bits(double value) { uint64_t result; memcpy(&result, &value, sizeof(result)); return result; }
static void run(const char *name, const char *expression, const te_variable *variables, size_t iterations, size_t samples, int mode) {
    size_t sample;
    for (sample = 0; sample < samples; ++sample) {
        size_t i; double start = now_seconds(); checksum = 0;
        x = 2; y = 3;
        if (mode == 2) {
            int error = 0; te_expr *root = te_compile(expression, variables, 2, &error);
            if (!root) abort();
            for (i = 0; i < iterations; ++i) {
                x = 1.0 + (double)(i % 10);
                y = 1.0 + (double)(i % 5);
                checksum += bits(te_eval(root));
            }
            te_free(root);
        } else {
            for (i = 0; i < iterations; ++i) {
                int error = 0; te_expr *root = te_compile(expression, variables, 2, &error);
                if (!root) abort();
                checksum += root->type == 1;
                if (mode == 1) checksum += bits(te_eval(root));
                te_free(root);
            }
        }
        printf("c,%s,%.9f,%zu,%" PRIu64 "\n", name, now_seconds() - start, iterations, checksum);
    }
}
int main(int argc, char **argv) {
    char *expression; size_t iterations, samples;
    te_variable variables[] = {{"x", &x, 0, 0}, {"y", &y, 0, 0}};
    if (argc != 4) return 2;
    expression = read_expression(argv[1]); iterations = strtoull(argv[2], NULL, 10); samples = strtoull(argv[3], NULL, 10);
    if (!expression || !iterations || !samples) return 3;
    run("compile", expression, variables, iterations, samples, 0);
    run("compile_eval", expression, variables, iterations, samples, 1);
    run("repeated_eval", expression, variables, iterations, samples, 2);
    free(expression); return 0;
}
