# Árbol binario de búsqueda: insertar y recorrer en orden.

class Nodo:
    def __init__(self, valor):
        self.valor = valor
        self.izq = None
        self.der = None


def insertar(raiz, valor):
    nuevo = Nodo(valor)
    if raiz is None:
        return nuevo
    actual = raiz
    while True:
        if valor < actual.valor:
            if actual.izq is None:
                actual.izq = nuevo
                return raiz
            actual = actual.izq
        else:
            if actual.der is None:
                actual.der = nuevo
                return raiz
            actual = actual.der


def en_orden(nodo, salida):
    if nodo is not None:
        en_orden(nodo.izq, salida)
        salida.append(nodo.valor)
        en_orden(nodo.der, salida)


def construir(valores):
    raiz = None
    for valor in valores:
        raiz = insertar(raiz, valor)
    return raiz


raiz = construir([50, 30, 70, 20, 40, 60, 80])
salida = []
en_orden(raiz, salida)
print("En orden:", salida)
