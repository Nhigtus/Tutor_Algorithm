# Merge sort: divide y vencerás.

def mezclar(izq, der):
    resultado = []
    i = j = 0
    while i < len(izq) and j < len(der):
        if izq[i] <= der[j]:
            resultado.append(izq[i])
            i += 1
        else:
            resultado.append(der[j])
            j += 1
    return resultado + izq[i:] + der[j:]


def merge_sort(lista):
    if len(lista) <= 1:
        return lista
    mitad = len(lista) // 2
    izq = merge_sort(lista[:mitad])
    der = merge_sort(lista[mitad:])
    return mezclar(izq, der)


print(merge_sort([38, 27, 43, 3, 9, 82, 10, 19]))
