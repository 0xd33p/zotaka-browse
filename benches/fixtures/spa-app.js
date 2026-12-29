const response = await fetch('/spa-data.json')
const data = await response.json()

const app = document.querySelector('#app')
const heading = document.createElement('h2')
heading.textContent = `Items (${data.items.length})`
const list = document.createElement('ul')

for (const item of data.items) {
  const entry = document.createElement('li')
  entry.dataset.item = String(item.id)
  entry.textContent = `${item.title} — ${item.status}`
  list.appendChild(entry)
}

app.appendChild(heading)
app.appendChild(list)
document.querySelector('#status').textContent = `Loaded ${data.items.length} items`
document.title = `SPA Fixture (${data.items.length} items)`
document.documentElement.dataset.benchReady = '1'
