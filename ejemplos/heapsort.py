# Heapsort: ordenar con un montículo guardado en una lista.

def hundir(monticulo, i, n):
    while True:
        mayor = i
        izq = 2 * i + 1
        der = 2 * i + 2
        if izq < n and monticulo[izq] > monticulo[mayor]:
            mayor = izq
        if der < n and monticulo[der] > monticulo[mayor]:
            mayor = der
        if mayor == i:
            return
        monticulo[i], monticulo[mayor] = monticulo[mayor], monticulo[i]
        i = mayor


def heapsort(monticulo):
    n = len(monticulo)
    for i in range(n // 2 - 1, -1, -1):
        hundir(monticulo, i, n)
    for fin in range(n - 1, 0, -1):
        monticulo[0], monticulo[fin] = monticulo[fin], monticulo[0]
        hundir(monticulo, 0, fin)


monticulo = [4, 10, 3, 5, 1, 8]
heapsort(monticulo)
print(monticulo)
