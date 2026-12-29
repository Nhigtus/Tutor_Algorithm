# Búsqueda lineal: mirar uno por uno hasta encontrarlo.

def buscar(lista, objetivo):
    for i in range(len(lista)):
        if lista[i] == objetivo:
            return i
    return -1


numeros = [2, 5, 8, 12, 16, 23, 38, 56, 72, 91]
print("Está en la posición", buscar(numeros, 72))
