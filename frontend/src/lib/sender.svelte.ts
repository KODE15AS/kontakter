// Sperre for skjemaer og knapper som oppretter eller endrer noe. Mens ett
// kall går, er `opptatt` sann (knappen slås av med den), og et nytt kall blir
// ikke sendt. Et dobbeltklikk gir derfor bare ett kall.

export class Sender {
  opptatt = $state(false)

  /** Kjører `f` når ingen annen kjører, og gir svaret. Ellers `undefined`. */
  async send<T>(f: () => Promise<T>): Promise<T | undefined> {
    if (this.opptatt) return undefined
    this.opptatt = true
    try {
      return await f()
    } finally {
      this.opptatt = false
    }
  }
}
