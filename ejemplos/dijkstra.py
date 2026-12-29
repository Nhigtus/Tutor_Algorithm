# Dijkstra: caminos más cortos con cola de prioridad.
import heapq


def dijkstra(grafo, origen):
    distancia = {nodo: float("inf") for nodo in grafo}
    previo = {nodo: None for nodo in grafo}
    distancia[origen] = 0
    visitados = set()
    cola = [(0, origen)]
    while cola:
        costo, actual = heapq.heappop(cola)
        if actual in visitados:
            continue
        visitados.add(actual)
        for vecino, peso in grafo[actual]:
            nuevo = costo + peso
            if nuevo < distancia[vecino]:
                distancia[vecino] = nuevo
                previo[vecino] = actual
                heapq.heappush(cola, (nuevo, vecino))
    return distancia, previo


grafo = {
    "A": [("B", 4), ("C", 2)],
    "B": [("D", 5)],
    "C": [("B", 1), ("D", 8), ("E", 10)],
    "D": [("E", 2), ("F", 6)],
    "E": [("F", 3)],
    "F": [],
}
distancia, previo = dijkstra(grafo, "A")

camino = ["F"]
while previo[camino[0]] is not None:
    camino.insert(0, previo[camino[0]])
print("De A a F:", " -> ".join(camino), "=", distancia["F"])
