import { describe, expect, it, vi } from 'vitest'
import { Sender } from './sender.svelte'

/** Et kall som henger til `slipp` kalles. */
function hengende() {
  let slipp!: (v: string) => void
  const lovnad = new Promise<string>((r) => (slipp = r))
  return { lovnad, slipp }
}

describe('Sender', () => {
  it('sender bare én gang når det klikkes to ganger mens kallet går', async () => {
    const s = new Sender()
    const h = hengende()
    const kall = vi.fn(() => h.lovnad)

    const forste = s.send(kall)
    expect(s.opptatt).toBe(true)
    const andre = s.send(kall)

    h.slipp('ok')
    expect(await forste).toBe('ok')
    expect(await andre).toBeUndefined()
    expect(kall).toHaveBeenCalledTimes(1)
    expect(s.opptatt).toBe(false)
  })

  it('kan sende igjen når kallet er ferdig, også etter en feil', async () => {
    const s = new Sender()
    await expect(s.send(() => Promise.reject(new Error('nei')))).rejects.toThrow('nei')
    expect(s.opptatt).toBe(false)

    const kall = vi.fn(async () => 1)
    await s.send(kall)
    await s.send(kall)
    expect(kall).toHaveBeenCalledTimes(2)
  })
})
