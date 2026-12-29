// Torres de Hanoi: mover n discos resolviendo dos problemas más pequeños.
#include <stdio.h>

int movimientos = 0;

void hanoi(int n, char origen, char destino, char auxiliar) {
    if (n == 0) {
        return;
    }
    hanoi(n - 1, origen, auxiliar, destino);
    movimientos++;
    printf("Disco %d: %c a %c\n", n, origen, destino);
    hanoi(n - 1, auxiliar, destino, origen);
}

int main(void) {
    hanoi(3, 'A', 'C', 'B');
    printf("Movimientos: %d\n", movimientos);
    return 0;
}
