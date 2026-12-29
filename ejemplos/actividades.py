# Selección de actividades: algoritmo voraz.
# Siempre se elige la que termina primero.

def seleccionar(actividades):
    actividades = sorted(actividades, key=lambda a: a[1])
    elegidas = []
    fin_actual = 0
    for inicio, fin in actividades:
        if inicio >= fin_actual:
            elegidas.append((inicio, fin))
            fin_actual = fin
    return elegidas


actividades = [(1, 4), (3, 5), (0, 6), (5, 7), (3, 9), (6, 10), (8, 11)]
print("Elegidas:", seleccionar(actividades))
