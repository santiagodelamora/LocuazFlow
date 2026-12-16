"""Phase-1 benchmark texts: clip name -> (Piper voice, reference text).

Original texts written for LocuazFlow; no numbers, so digit/word style
does not count as an error."""

TEXTS = {
 "correo-es_ES": ("vits-piper-es_ES-davefx-medium",
  "Hola a todos. Os escribo para confirmar que la reunión del jueves se mantiene a la misma hora. "
  "Traed por favor el informe de ventas del trimestre y las propuestas para la campaña de primavera. "
  "Si alguien no puede asistir, que me avise antes del miércoles por la tarde. Un saludo y gracias."),
 "mensaje-es_MX": ("vits-piper-es_MX-ald-medium",
  "Oye, ya llegué a la oficina pero no encuentro las llaves del almacén. ¿Sabes si las dejó Martín en el cajón de la recepción? "
  "También necesito que me mandes la lista de pedidos pendientes, porque el proveedor quiere saber cuántas cajas le vamos a comprar esta semana."),
 "notas-es_AR": ("vits-piper-es_AR-daniela-high",
  "Notas de la llamada con el cliente. Quiere que la aplicación funcione sin conexión y que los datos se guarden solo en el teléfono. "
  "Le preocupa la privacidad de sus empleados. Pidió una demostración para la semana que viene y un presupuesto detallado con el costo de mantenimiento anual."),
 "memo-largo-es_ES": ("vits-piper-es_ES-davefx-medium",
  "Este documento resume el estado del proyecto al cierre del mes. "
  "El equipo terminó la primera versión de la aplicación de escritorio, que ya permite dictar en cualquier programa con un atajo de teclado. "
  "El texto aparece donde está el cursor y el portapapeles se restaura al terminar. "
  "Durante las pruebas internas detectamos que las grabaciones largas tardaban demasiado, así que ahora el audio se corta en las pausas y cada fragmento se procesa por separado. "
  "Con este cambio, una nota de varios minutos se transcribe en pocos segundos en un portátil normal. "
  "También añadimos la descarga de modelos desde la propia aplicación. "
  "Antes había que buscar el archivo, comprobar su firma y descomprimirlo a mano, algo que muchos usuarios no sabían hacer. "
  "Ahora basta con pulsar un botón, y la aplicación verifica el archivo antes de usarlo. "
  "Es la única conexión a internet que hace el programa, y solo ocurre cuando el usuario la pide. "
  "Para el mes que viene quedan tres tareas importantes. "
  "La primera es probar la aplicación en ordenadores con Windows y con macOS, porque hasta ahora solo la hemos usado en Linux. "
  "La segunda es mostrar el texto mientras la persona habla, para que no tenga que esperar al final. "
  "La tercera es preparar los instaladores, de modo que nadie necesite compilar el código para probarla. "
  "Si todo sale bien, publicaremos una versión preliminar para que la comunidad nos ayude a encontrar errores. "
  "Agradecemos a todas las personas que han enviado grabaciones de su voz, porque gracias a ellas podemos medir la calidad en distintos acentos. "
  "Seguiremos informando de los avances en las próximas semanas."),
}
