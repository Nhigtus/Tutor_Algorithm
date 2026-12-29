# Ordenamiento por inserción: cada número se corre hasta su lugar.

def insercion(lista):
    for i in range(1, len(lista)):
        actual = lista[i]
        j = i
        while j > 0 and lista[j - 1] > actual:
            lista[j] = lista[j - 1]
            j -= 1
        lista[j] = actual


numeros = [7, 2, 9, 4, 1, 8, 3, 6]
insercion(numeros)
print(numeros)
