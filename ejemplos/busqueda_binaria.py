# Búsqueda binaria: en una lista ordenada, cada pregunta descarta la mitad.

def buscar(lista, objetivo):
    inicio, fin = 0, len(lista) - 1
    while inicio <= fin:
        mitad = (inicio + fin) // 2
        if lista[mitad] == objetivo:
            return mitad
        if lista[mitad] < objetivo:
            inicio = mitad + 1
        else:
            fin = mitad - 1
    return -1


numeros = [2, 5, 8, 12, 16, 23, 38, 56, 72, 91]
print("Está en la posición", buscar(numeros, 72))
