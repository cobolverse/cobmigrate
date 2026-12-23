       IDENTIFICATION DIVISION.
       PROGRAM-ID. PROBE.
       ENVIRONMENT DIVISION.
       INPUT-OUTPUT SECTION.
       FILE-CONTROL.
           SELECT F ASSIGN TO "probe.dat"
               ORGANIZATION SEQUENTIAL.
       DATA DIVISION.
       FILE SECTION.
       FD F
           RECORDING MODE IS F
           LABEL RECORDS ARE STANDARD
           DATA RECORD IS F-REC.
       01 F-REC PIC X(10).
       PROCEDURE DIVISION.
       MAIN-PARA.
           OPEN OUTPUT F
           MOVE "hello" TO F-REC
           WRITE F-REC
           CLOSE F
           MOVE SPACES TO F-REC
           OPEN INPUT F
           READ F AT END DISPLAY "empty" END-READ
           CLOSE F
           DISPLAY F-REC
           STOP RUN.
