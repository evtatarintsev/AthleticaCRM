# Importing clients from a spreadsheet

Import moves clients from a `.csv`, `.xlsx` or `.xls` file — for example, from another CRM or from Excel.

## Import in settings

1. Open **Settings** → **Import from CSV** and click **Choose file**.
2. For each column of the file choose what it contains: **Name**, **Birthday**, **Gender**, **Client source**, **Balance** or **Custom field** (your [additional attributes](/help/client-extra-info)). Mark columns you don't need as **Do not import**.
3. If there is a gender column, map its values to genders and set the **Default gender**. Source values can be mapped to an existing source, created as a **New source** or skipped.
4. If dates in the file are written unusually, set the **Date format**, for example `dd.MM.yyyy`. Leave it empty and the system detects the format itself.
5. Click **Validate**. The system shows how many rows will be imported and how many skipped, and why.
6. Click **Import**.

Any employee can import in settings.

Limitation: this import does not transfer phones or emails. If you need contacts, use the AI assistant.

## Import with the AI assistant

The AI assistant imports clients together with phones from a `.csv` or `.xlsx` spreadsheet (up to 1000 rows) or from a photo of a paper register.

1. Open the **AI assistant** (button in the top bar; on a phone — in the account menu).
2. Attach the file or photo and send the message.
3. The assistant maps the columns, asks if something is unclear and shows a card: whom it will create, who already exists (same phone) and who looks like a duplicate (same full name).
4. Check the card and confirm it with the button or by replying "yes".

The assistant is available if the organisation owner has turned it on in **Settings** → **AI assistant** and the employee has the **AI assistant** permission (see [Employees, roles and permissions](/help/employees-roles)).
