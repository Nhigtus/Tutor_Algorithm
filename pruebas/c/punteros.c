#include <stdio.h>
#include <stdlib.h>

void cambiar(int *a, int *b) { int t = *a; *a = *b; *b = t; }
int suma(const int *v, int n) { int s = 0; for (int i = 0; i < n; i++) s += v[i]; return s; }
int doble(int x) { return 2 * x; }
int cuadrado(int x) { return x * x; }
int aplicar(int (*f)(int), int x) { return f(x); }
int comparar(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }

int main() {
    int x = 3, y = 4;
    cambiar(&x, &y);
    printf("%d %d\n", x, y);
    int v[] = {5, 3, 8, 1, 9, 2};
    int n = sizeof(v) / sizeof(v[0]);
    printf("%d %d\n", n, suma(v, n));
    int *p = v;
    while (p < v + n) { printf("%d ", *p++); }
    printf("| %ld\n", p - v);
    p = &v[2];
    printf("%d %d %d %d\n", p[-1], p[1], *(p + 2), 2[v]);
    qsort(v, n, sizeof(int), comparar);
    for (int i = 0; i < n; i++) printf("%d%s", v[i], i < n - 1 ? ", " : "\n");
    int clave = 8;
    int *q = bsearch(&clave, v, n, sizeof(int), comparar);
    printf("%ld\n", q ? q - v : -1L);
    int (*ops[2])(int) = {doble, cuadrado};
    for (int i = 0; i < 2; i++) printf("%d ", aplicar(ops[i], 7));
    printf("%d\n", (*ops[1])(5));
    int **m = malloc(3 * sizeof(int *));
    for (int i = 0; i < 3; i++) {
        m[i] = malloc(4 * sizeof *m[i]);
        for (int j = 0; j < 4; j++) m[i][j] = i * j;
    }
    int total = 0;
    for (int i = 0; i < 3; i++) for (int j = 0; j < 4; j++) total += m[i][j];
    printf("%d %d\n", total, *(*(m + 2) + 3));
    for (int i = 0; i < 3; i++) free(m[i]);
    free(m);
    int *r = calloc(3, sizeof(int));
    r = realloc(r, 6 * sizeof(int));
    r[5] = 1;
    printf("%d %d\n", r[0], r[5]);
    free(r);
    int *nulo = NULL;
    if (!nulo) printf("nulo\n");
    int m2[2][3] = {{1, 2, 3}, {4, 5, 6}};
    int (*fila)[3] = m2;
    printf("%d %d %lu\n", fila[1][2], *(fila[0] + 1), sizeof(m2));
    return 0;
}
