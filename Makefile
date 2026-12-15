CC ?= cc
CFLAGS ?= -O2 -std=c99 -Wall -Wextra
LDLIBS ?= -lm
ORACLES := target/c-oracle-default target/c-oracle-right target/c-oracle-natlog target/c-oracle-right-natlog
ITERATIONS ?= 10000
SAMPLES ?= 7

.PHONY: all test benchmark clean
all: $(ORACLES)

target/c-oracle-default: tests/c_oracle.c upstream/tinyexpr.c upstream/tinyexpr.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -Iupstream tests/c_oracle.c upstream/tinyexpr.c -o $@ $(LDFLAGS) $(LDLIBS)

target/c-oracle-right: tests/c_oracle.c upstream/tinyexpr.c upstream/tinyexpr.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -DTE_POW_FROM_RIGHT -Iupstream tests/c_oracle.c upstream/tinyexpr.c -o $@ $(LDFLAGS) $(LDLIBS)

target/c-oracle-natlog: tests/c_oracle.c upstream/tinyexpr.c upstream/tinyexpr.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -DTE_NAT_LOG -Iupstream tests/c_oracle.c upstream/tinyexpr.c -o $@ $(LDFLAGS) $(LDLIBS)

target/c-oracle-right-natlog: tests/c_oracle.c upstream/tinyexpr.c upstream/tinyexpr.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -DTE_POW_FROM_RIGHT -DTE_NAT_LOG -Iupstream tests/c_oracle.c upstream/tinyexpr.c -o $@ $(LDFLAGS) $(LDLIBS)

test: all
	cargo test -j 2

benches/c_bench: benches/c_bench.c upstream/tinyexpr.c upstream/tinyexpr.h
	$(CC) $(CPPFLAGS) $(CFLAGS) -Iupstream benches/c_bench.c upstream/tinyexpr.c -o $@ $(LDFLAGS) $(LDLIBS)

benchmark: benches/c_bench
	cargo build --release -j 2 --example tinyexpr_bench
	./benches/c_bench benches/workload.txt $(ITERATIONS) $(SAMPLES) > benches/results.txt
	./target/release/examples/tinyexpr_bench benches/workload.txt $(ITERATIONS) $(SAMPLES) >> benches/results.txt
	@cat benches/results.txt

clean:
	cargo clean
	rm -f benches/c_bench
