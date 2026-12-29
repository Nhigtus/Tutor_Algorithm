//! Biblioteca estándar disponible. Se declara con C de verdad: el analizador
//! comprueba los tipos de estas funciones igual que los del usuario.
//! Lo que hace cada una está en `lib.rs`.

pub const ALL: &[(&str, &str)] = &[
    ("stddef.h", "typedef unsigned long size_t; typedef long ptrdiff_t;\n#define NULL ((void*)0)\n"),
    (
        "stdio.h",
        "#include <stddef.h>
typedef struct __FILE FILE;
#define EOF (-1)
#define stdin ((FILE*)1)
#define stdout ((FILE*)2)
#define stderr ((FILE*)3)
int printf(const char *f, ...); int scanf(const char *f, ...);
int fprintf(FILE *s, const char *f, ...); int fscanf(FILE *s, const char *f, ...);
int sprintf(char *d, const char *f, ...); int snprintf(char *d, size_t n, const char *f, ...);
int sscanf(const char *t, const char *f, ...);
int puts(const char *s); int putchar(int c); int getchar(void);
char *fgets(char *d, int n, FILE *s); int fputs(const char *s, FILE *f);
int fputc(int c, FILE *f); int putc(int c, FILE *f); int fgetc(FILE *f); int getc(FILE *f);
int fflush(FILE *f); void perror(const char *s);
",
    ),
    (
        "stdlib.h",
        "#include <stddef.h>
#define EXIT_SUCCESS 0
#define EXIT_FAILURE 1
#define RAND_MAX 2147483647
void *malloc(size_t n); void *calloc(size_t n, size_t s); void *realloc(void *p, size_t n); void free(void *p);
int abs(int x); long labs(long x); long long llabs(long long x);
int atoi(const char *s); long atol(const char *s); double atof(const char *s);
long strtol(const char *s, char **e, int b); double strtod(const char *s, char **e);
int rand(void); void srand(unsigned int s); void exit(int c); void abort(void); int system(const char *s);
void qsort(void *b, size_t n, size_t s, int (*c)(const void *, const void *));
void *bsearch(const void *k, const void *b, size_t n, size_t s, int (*c)(const void *, const void *));
",
    ),
    (
        "string.h",
        "#include <stddef.h>
size_t strlen(const char *s); char *strcpy(char *d, const char *s); char *strncpy(char *d, const char *s, size_t n);
char *strcat(char *d, const char *s); char *strncat(char *d, const char *s, size_t n);
int strcmp(const char *a, const char *b); int strncmp(const char *a, const char *b, size_t n);
int strcasecmp(const char *a, const char *b);
char *strchr(const char *s, int c); char *strrchr(const char *s, int c); char *strstr(const char *s, const char *t);
char *strdup(const char *s); char *strtok(char *s, const char *d); size_t strcspn(const char *s, const char *d);
size_t strspn(const char *s, const char *d);
void *memset(void *d, int c, size_t n); void *memcpy(void *d, const void *s, size_t n);
void *memmove(void *d, const void *s, size_t n); int memcmp(const void *a, const void *b, size_t n);
",
    ),
    (
        "math.h",
        "#define M_PI 3.14159265358979323846
#define M_E 2.7182818284590452354
#define INFINITY (1e999f)
#define NAN (__nan())
#define HUGE_VAL 1e999
double __nan(void);
double sqrt(double x); double cbrt(double x); double pow(double x, double y); double fabs(double x);
double floor(double x); double ceil(double x); double round(double x); double trunc(double x);
double fmod(double x, double y); double hypot(double x, double y); double fmax(double x, double y); double fmin(double x, double y);
double sin(double x); double cos(double x); double tan(double x); double asin(double x); double acos(double x);
double atan(double x); double atan2(double y, double x); double sinh(double x); double cosh(double x); double tanh(double x);
double exp(double x); double log(double x); double log2(double x); double log10(double x);
float sqrtf(float x); float fabsf(float x); float powf(float x, float y); float floorf(float x); float ceilf(float x);
long lround(double x); int isnan(double x); int isinf(double x);
",
    ),
    (
        "ctype.h",
        "int isalpha(int c); int isdigit(int c); int isalnum(int c); int isspace(int c); int isupper(int c);
int islower(int c); int ispunct(int c); int isxdigit(int c); int isprint(int c); int toupper(int c); int tolower(int c);
",
    ),
    (
        "limits.h",
        "#define CHAR_BIT 8
#define CHAR_MAX 127
#define CHAR_MIN (-128)
#define UCHAR_MAX 255
#define SHRT_MAX 32767
#define SHRT_MIN (-32768)
#define INT_MAX 2147483647
#define INT_MIN (-2147483647-1)
#define UINT_MAX 4294967295U
#define LONG_MAX 9223372036854775807L
#define LONG_MIN (-9223372036854775807L-1L)
#define ULONG_MAX 18446744073709551615UL
#define LLONG_MAX 9223372036854775807LL
#define LLONG_MIN (-9223372036854775807LL-1LL)
",
    ),
    (
        "float.h",
        "#define DBL_MAX 1.7976931348623157e308
#define DBL_MIN 2.2250738585072014e-308
#define DBL_EPSILON 2.220446049250313e-16
#define FLT_MAX 3.40282347e38f
#define FLT_MIN 1.17549435e-38f
#define FLT_EPSILON 1.1920929e-07f
",
    ),
    ("stdbool.h", "#define bool _Bool\n#define true 1\n#define false 0\n"),
    (
        "stdint.h",
        "typedef signed char int8_t; typedef short int16_t; typedef int int32_t; typedef long int64_t;
typedef unsigned char uint8_t; typedef unsigned short uint16_t; typedef unsigned int uint32_t; typedef unsigned long uint64_t;
typedef long intptr_t; typedef unsigned long uintptr_t;
#define INT32_MAX 2147483647
#define INT32_MIN (-2147483647-1)
#define UINT32_MAX 4294967295U
#define INT64_MAX 9223372036854775807L
#define INT64_MIN (-9223372036854775807L-1L)
#define UINT64_MAX 18446744073709551615UL
#define SIZE_MAX 18446744073709551615UL
",
    ),
    (
        "time.h",
        "#include <stddef.h>
#define CLOCKS_PER_SEC 1000000L
typedef long time_t; typedef long clock_t;
time_t time(time_t *t); clock_t clock(void); double difftime(time_t a, time_t b);
",
    ),
    ("assert.h", "void __assert(const char *s);\n#define assert(x) ((x) ? (void)0 : __assert(#x))\n"),
];

pub fn names() -> String {
    ALL.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
}

/// Cabecera que declara un nombre, para sugerirla cuando falta.
pub fn declares(name: &str) -> Option<&'static str> {
    let word = |t: &str| {
        t.match_indices(name).any(|(i, _)| {
            let edge = |c: Option<char>| !c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            edge(t[..i].chars().next_back()) && edge(t[i + name.len()..].chars().next())
        })
    };
    if name.len() < 3 {
        return None;
    }
    // stddef.h casi nadie la incluye: se prefiere stdlib.h o stdio.h.
    if matches!(name, "NULL" | "size_t") {
        return Some("stdlib.h");
    }
    ALL.iter().find(|(_, t)| word(t)).map(|(n, _)| *n)
}
