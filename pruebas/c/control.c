#include <stdio.h>
#define MAX 5
#define CUAD(x) ((x) * (x))
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define PI 3.14159
#define INTERCAMBIO(t, a, b) do { t tmp = a; a = b; b = tmp; } while (0)
#ifdef MAX
#define MODO "con max"
#else
#define MODO "sin max"
#endif
#if MAX > 3 && !defined(OTRO)
int global = MAX * 2;
#else
int global = 1;
#endif
static int contador(void) { static int n = 0; return ++n; }
int fact(int n) { return n <= 1 ? 1 : n * fact(n - 1); }
int par(int n);
int impar(int n) { return n == 0 ? 0 : par(n - 1); }
int par(int n) { if (n == 0) return 1; return impar(n - 1); }
const char *dia(int d) {
    switch (d) {
        case 0: return "domingo";
        case 1: case 2: return "inicio";
        case 3: { int x = d; if (x) return "mitad"; }
        default: return "otro";
    }
}
int main(void) {
    int i = 0, s = 0;
    do { s += i; i++; } while (i < 10);
    printf("%d %s %d\n", s, MODO, global);
    for (i = 0; ; i++) { if (i % 2) continue; if (i > 8) break; printf("%d ", i); }
    printf("\n");
    for (int a = 0, b = 10; a < b; a++, b--) if (a == 3) printf("%d %d\n", a, b);
    while (i --> 0) { if (i == 5) break; }
    printf("%d\n", i);
    for (int d = 0; d < 5; d++) printf("%s ", dia(d));
    int c1 = contador(), c2 = contador();
    printf("\n%d %d %d\n", c1, c2, fact(10));
    printf("%d %d %.2f\n", CUAD(3 + 1), MIN(4, 2), PI * CUAD(2));
    int x = 1, y = 2;
    INTERCAMBIO(int, x, y);
    printf("%d %d %d %d\n", x, y, par(10), impar(7));
    int k = 0, r = 0;
    switch (3) { case 1: r += 1; case 3: r += 3; case 4: r += 4; break; case 5: r += 5; }
    for (; k < 3; k++) { int k2 = k; { int k = k2 * 10; r += k; } }
    printf("%d %d\n", r, k);
    if (x > 1) if (y > 5) puts("a"); else puts("b");
    int z = (x > 0 && y / x == 0) || (1 / (x - 2 + 1) > 5);
    printf("%d\n", z);
    printf("uno " "dos " "tres\n");
    return 0;
}
