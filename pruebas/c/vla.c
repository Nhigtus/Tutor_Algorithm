#include <stdio.h>
void llenar(int n, int m, int a[n][m]) { for (int i = 0; i < n; i++) for (int j = 0; j < m; j++) a[i][j] = i * m + j; }
int traza(int n, int a[n][n]) { int t = 0; for (int i = 0; i < n; i++) t += a[i][i]; return t; }
#define V 4
int g[V][V] = {{0, 5, 0, 10}, {0, 0, 3, 0}, {0, 0, 0, 1}, {0}};
void mostrar(int m[V][V]) { for (int i = 0; i < V; i++) { for (int j = 0; j < V; j++) printf("%3d", m[i][j]); printf("\n"); } }
int suma(int a[][3], int n) { int s = 0; for (int i = 0; i < n; i++) for (int j = 0; j < 3; j++) s += a[i][j]; return s; }
int main() {
    int n = 3;
    int a[n][n];
    llenar(n, n, a);
    printf("%d %lu\n", traza(n, a), sizeof(a));
    mostrar(g);
    int b[2][3] = {1, 2, 3, 4};
    printf("%d %d\n", suma(b, 2), b[1][1]);
    int c[5] = {[2] = 7, 8}, d[] = {[4] = 1};
    printf("%d %d %d %lu\n", c[2], c[3], c[4], sizeof d / sizeof *d);
    int t[2][2][2] = {{{1, 2}, {3, 4}}, {{5, 6}, {7, 8}}};
    printf("%d\n", t[1][0][1]);
    double w[n + 1];
    for (int i = 0; i <= n; i++) w[i] = i / 2.0;
    printf("%.1f\n", w[n]);
    return 0;
}
