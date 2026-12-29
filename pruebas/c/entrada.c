#include <stdio.h>
int main() {
    int n, v[10]; double x; char nombre[20], c;
    printf("n: ");
    scanf("%d", &n);
    for (int i = 0; i < n; i++) scanf("%d", &v[i]);
    int s = 0; for (int i = 0; i < n; i++) s += v[i];
    printf("suma %d\n", s);
    scanf("%lf %s", &x, nombre);
    getchar();
    scanf("%c", &c);
    getchar();
    char linea[30];
    fgets(linea, 30, stdin);
    printf("%.2f %s [%c] %s", x, nombre, c, linea);
    int leidos = scanf("%d", &n);
    printf("%d\n", leidos);
    while (scanf("%d", &n) == 1) printf("%d;", n);
    printf("\n");
    return 0;
}
