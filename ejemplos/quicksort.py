# Quicksort en el mismo arreglo (partición de Lomuto).

def particion(lista, inicio, fin):
    pivote = lista[fin]
    i = inicio
    for j in range(inicio, fin):
        if lista[j] < pivote:
            lista[i], lista[j] = lista[j], lista[i]
            i += 1
    lista[i], lista[fin] = lista[fin], lista[i]
    return i


def quicksort(lista, inicio, fin):
    if inicio < fin:
        p = particion(lista, inicio, fin)
        quicksort(lista, inicio, p - 1)
        quicksort(lista, p + 1, fin)


numeros = [7, 2, 9, 4, 1, 8, 3, 6]
quicksort(numeros, 0, len(numeros) - 1)
print(numeros)
