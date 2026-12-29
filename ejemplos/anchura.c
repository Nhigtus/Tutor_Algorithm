// Recorrido en anchura (BFS) con una cola guardada en un arreglo.
#include <stdio.h>
#include <stdbool.h>
#define V 6

void bfs(int grafo[V][V], int inicio) {
    bool visitado[V] = {false};
    int cola[V];
    int frente = 0, final = 0;
    cola[final++] = inicio;
    visitado[inicio] = true;
    while (frente < final) {
        int actual = cola[frente++];
        printf("%d ", actual);
        for (int vecino = 0; vecino < V; vecino++) {
            if (grafo[actual][vecino] && !visitado[vecino]) {
                visitado[vecino] = true;
                cola[final++] = vecino;
            }
        }
    }
    printf("\n");
}

int main(void) {
    int grafo[V][V] = {
        {0, 1, 1, 0, 0, 0},
        {1, 0, 0, 1, 1, 0},
        {1, 0, 0, 0, 0, 1},
        {0, 1, 0, 0, 0, 0},
        {0, 1, 0, 0, 0, 1},
        {0, 0, 1, 0, 1, 0},
    };
    bfs(grafo, 0);
    return 0;
}
