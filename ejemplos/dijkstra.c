// Dijkstra con matriz de adyacencia: 0 significa que no hay arista.
#include <stdio.h>
#include <limits.h>
#include <stdbool.h>
#define V 6

int mas_cercano(int distancia[], bool visitado[]) {
    int mejor = -1;
    for (int i = 0; i < V; i++) {
        if (!visitado[i] && (mejor == -1 || distancia[i] < distancia[mejor])) {
            mejor = i;
        }
    }
    return mejor;
}

void dijkstra(int grafo[V][V], int origen, int distancia[]) {
    bool visitado[V] = {false};
    int previo[V];
    for (int i = 0; i < V; i++) {
        distancia[i] = INT_MAX;
        previo[i] = -1;
    }
    distancia[origen] = 0;
    for (int paso = 0; paso < V; paso++) {
        int actual = mas_cercano(distancia, visitado);
        if (distancia[actual] == INT_MAX) {
            break;
        }
        visitado[actual] = true;
        for (int vecino = 0; vecino < V; vecino++) {
            if (grafo[actual][vecino] > 0) {
                int nuevo = distancia[actual] + grafo[actual][vecino];
                if (nuevo < distancia[vecino]) {
                    distancia[vecino] = nuevo;
                    previo[vecino] = actual;
                }
            }
        }
    }
}

int main(void) {
    int grafo[V][V] = {
        {0, 4, 2, 0, 0, 0},
        {0, 0, 0, 5, 0, 0},
        {0, 1, 0, 8, 10, 0},
        {0, 0, 0, 0, 2, 6},
        {0, 0, 0, 0, 0, 3},
        {0, 0, 0, 0, 0, 0},
    };
    int distancia[V];
    dijkstra(grafo, 0, distancia);
    for (int i = 0; i < V; i++) {
        printf("De 0 a %d: %d\n", i, distancia[i]);
    }
    return 0;
}
