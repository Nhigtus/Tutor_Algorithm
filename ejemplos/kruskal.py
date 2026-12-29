# Kruskal: el árbol más barato que une todo el grafo, con conjuntos disjuntos.
# padre[x] dice de quién cuelga x. Quien es su propio padre representa al conjunto.

def buscar(padre, x):
    while padre[x] != x:
        padre[x] = padre[padre[x]]  # acorta el camino
        x = padre[x]
    return x


def kruskal(aristas, n):
    padre = list(range(n))
    arbol = []
    for a, b, peso in sorted(aristas, key=lambda arista: arista[2]):
        raiz_a = buscar(padre, a)
        raiz_b = buscar(padre, b)
        if raiz_a != raiz_b:  # unirlas no forma un ciclo
            padre[raiz_a] = raiz_b
            arbol.append((a, b, peso))
    return arbol


aristas = [(0, 1, 4), (0, 2, 3), (1, 2, 1), (1, 3, 2), (2, 3, 4), (3, 4, 2), (4, 5, 6), (3, 5, 7)]
arbol = kruskal(aristas, 6)
print("Aristas elegidas:", arbol)
print("Costo total:", sum(peso for _, _, peso in arbol))
