#include <stdio.h>
#include <stdlib.h>
#include <limits.h>
#include <math.h>
#define V 6
#define INF INT_MAX

void mezclar(int a[], int l, int m, int r) {
    int n1 = m - l + 1, n2 = r - m, L[n1], R[n2];
    for (int i = 0; i < n1; i++) L[i] = a[l + i];
    for (int j = 0; j < n2; j++) R[j] = a[m + 1 + j];
    int i = 0, j = 0, k = l;
    while (i < n1 && j < n2) a[k++] = L[i] <= R[j] ? L[i++] : R[j++];
    while (i < n1) a[k++] = L[i++];
    while (j < n2) a[k++] = R[j++];
}
void merge_sort(int a[], int l, int r) {
    if (l < r) { int m = l + (r - l) / 2; merge_sort(a, l, m); merge_sort(a, m + 1, r); mezclar(a, l, m, r); }
}
void quick(int *a, int n) {
    if (n < 2) return;
    int p = a[n / 2], i, j;
    for (i = 0, j = n - 1;; i++, j--) {
        while (a[i] < p) i++;
        while (a[j] > p) j--;
        if (i >= j) break;
        int t = a[i]; a[i] = a[j]; a[j] = t;
    }
    quick(a, i);
    quick(a + i, n - i);
}
void dijkstra(int g[V][V], int o) {
    int d[V], vis[V] = {0};
    for (int i = 0; i < V; i++) d[i] = INF;
    d[o] = 0;
    for (int c = 0; c < V - 1; c++) {
        int u = -1;
        for (int i = 0; i < V; i++) if (!vis[i] && (u == -1 || d[i] < d[u])) u = i;
        if (d[u] == INF) break;
        vis[u] = 1;
        for (int v = 0; v < V; v++) if (g[u][v] && d[u] + g[u][v] < d[v]) d[v] = d[u] + g[u][v];
    }
    for (int i = 0; i < V; i++) d[i] == INF ? printf("INF ") : printf("%d ", d[i]);
    printf("\n");
}
int reinas(int f, int n, int *col) {
    if (f == n) return 1;
    int s = 0;
    for (int c = 0; c < n; c++) {
        int ok = 1;
        for (int i = 0; i < f && ok; i++) ok = col[i] != c && abs(col[i] - c) != f - i;
        if (ok) { col[f] = c; s += reinas(f + 1, n, col); }
    }
    return s;
}
int main() {
    int a[] = {38, 27, 43, 3, 9, 82, 10}, n = 7;
    merge_sort(a, 0, n - 1);
    for (int i = 0; i < n; i++) printf("%d ", a[i]);
    printf("\n");
    int b[] = {5, 2, 9, 1, 5, 6, -3, 0};
    quick(b, 8);
    for (int i = 0; i < 8; i++) printf("%d ", b[i]);
    printf("\n");
    int g[V][V] = {{0, 4, 2}, {0, 0, 0, 5}, {0, 1, 0, 8, 10}, {0, 0, 0, 0, 2, 6}, {0, 0, 0, 0, 0, 3}, {0}};
    dijkstra(g, 0);
    int col[5];
    printf("%d\n", reinas(0, 5, col));
    int dp[5][8] = {0}, p[] = {1, 3, 4, 5}, val[] = {1, 4, 5, 7};
    for (int i = 1; i <= 4; i++) for (int w = 0; w <= 7; w++) {
        dp[i][w] = dp[i - 1][w];
        if (p[i - 1] <= w && dp[i - 1][w - p[i - 1]] + val[i - 1] > dp[i][w]) dp[i][w] = dp[i - 1][w - p[i - 1]] + val[i - 1];
    }
    printf("%d %.4f %.0f %.3f\n", dp[4][7], sqrt(2), pow(2, 10), log(10));
    return 0;
}
