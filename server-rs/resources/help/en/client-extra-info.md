# Your own client information: additional attributes and notes

The client card has only the basic fields: name, gender, date of birth, lead source and contacts. There is no built-in field for anything else — uniform size, bike model, school, contract number. There are two ways to store it.

## Additional attributes — for data many clients have

An attribute is your own field in the client profile. It shows in the client form and card, can be a column in the client list, goes into the export and can be filled during import.

1. Open **Settings** → **Additional attributes**.
2. Click **Add attribute**.
3. Enter a **Label** (for example, "Bike model") and a **Field key** — lowercase Latin letters and `_`, for example `bike_model`. The key cannot be changed after creation.
4. Choose a **Field type**: String, Number, Date, Select (a list of choices in **Options**), Boolean, Phone, Email or URL.
5. If needed, tick **Required**, **Searchable** and **Sortable**, then save.

The field then appears in the **Additional fields** block of the client form: open the client card, click **Edit** and fill it in.

Attributes are shared by the whole organisation; any employee can set them up. If you delete an attribute, client values are kept but no longer shown.

## Notes — for free text about one client

Notes fit things you don't need to compare or filter: "call after 6 pm", "recovering from a knee injury".

1. Turn the section on: **Settings** → **Client card** → **Notes**. It is off by default.
2. Open the client card. In the **Notes** block type the **Note text** and click **Add**.

All employees see notes. Only the author can edit or delete a note. Turning the section off does not delete notes: they come back when it is turned on again.

## Which to choose

- You need to see the value in the list, search, sort or export it — use an **additional attribute**.
- It is a one-off remark about a particular person — use a **note**.

See also: [How to add a client](/help/client-create).
