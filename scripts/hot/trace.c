// Finds out which functions of a program really run. Its code is locked, so the first access to
// every page reports where it came from, and it is locked again a hundred times a second.
//   cc -O2 -shared -fPIC -o trace.so trace.c -lpthread
//   HOT_TRACE=ui.trace LD_PRELOAD=./trace.so target/release/duskytunes-ui     (then use everything)
//   kill -USR2 its process: writes the places, one a line: offset in the file, how often
#define _GNU_SOURCE
#include <link.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <ucontext.h>
#include <unistd.h>

static uintptr_t from, to, base;
static uint32_t *seen;
static char out[512];
static volatile int over;

static void touched(int sig, siginfo_t *info, void *ctx) {
    uintptr_t at = (uintptr_t)info->si_addr;
    if (at < from || at >= to) {
        signal(SIGSEGV, SIG_DFL);
        return;
    }
    uintptr_t pc = ((ucontext_t *)ctx)->uc_mcontext.gregs[REG_RIP];
    if (pc >= from && pc < to) __atomic_add_fetch(&seen[(pc - from) >> 4], 1, __ATOMIC_RELAXED);
    mprotect((void *)(at & ~4095ul), 4096, PROT_READ | PROT_EXEC);
}
static void *locks(void *none) {
    while (!over) {
        usleep(10000);
        mprotect((void *)from, to - from, PROT_NONE);
    }
    mprotect((void *)from, to - from, PROT_READ | PROT_EXEC);
    FILE *f = fopen(out, "w");
    for (uintptr_t i = 0; f && i < (to - from) >> 4; i++)
        if (seen[i]) fprintf(f, "%lx %u\n", (unsigned long)(from - base + (i << 4)), seen[i]);
    if (f) fclose(f);
    return none;
}
static void enough(int sig) { over = 1; }
static int first(struct dl_phdr_info *i, size_t size, void *data) {
    base = i->dlpi_addr;
    for (int k = 0; k < i->dlpi_phnum; k++)
        if (i->dlpi_phdr[k].p_type == PT_LOAD && (i->dlpi_phdr[k].p_flags & PF_X)) {
            from = (base + i->dlpi_phdr[k].p_vaddr) & ~4095ul;
            to = (base + i->dlpi_phdr[k].p_vaddr + i->dlpi_phdr[k].p_memsz + 4095) & ~4095ul;
        }
    return 1;
}
__attribute__((constructor)) static void go(void) {
    const char *name = getenv("HOT_TRACE");
    if (!name) return;
    strncpy(out, name, sizeof out - 1);
    unsetenv("LD_PRELOAD");
    unsetenv("HOT_TRACE");
    dl_iterate_phdr(first, 0);
    seen = mmap(0, ((to - from) >> 4) * 4, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    struct sigaction a = {.sa_sigaction = touched, .sa_flags = SA_SIGINFO | SA_NODEFER | SA_ONSTACK};
    sigaction(SIGSEGV, &a, 0);
    signal(SIGUSR2, enough);
    pthread_t t;
    pthread_create(&t, 0, locks, 0);
}
